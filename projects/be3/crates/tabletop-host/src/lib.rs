mod canonical;

use std::fmt;

use be_wasm_canonical::{Budget, Handles, Owed};
use uuid::Uuid;
use wasmi::errors::HostError;
use wasmi::{
    AsContextMut, Caller, Config, Engine, Error, Extern, FuncType, Instance, Linker, Memory,
    Module, Store, TypedFunc, TypedResumableCall, TypedResumableCallHostTrap, Val, ValType,
};

use canonical::{exports::program, glue, host};

pub use tabletop_api::{Command, GameAction, GameActionOption, GameScreen, Turn};

const TURN_FUEL: u64 = 10_000_000;

pub struct Game {
    engine: Engine,
    module: Module,
    linker: Linker<Presented>,
    name: String,
}

struct Presented {
    /// The command the game is resumed with.
    command: Vec<u8>,
    screen: Option<Vec<u8>>,
    /// The game's WASI (projects/be3/guides/app_libraries.md, Pure guests), from the zero seed in every
    /// instance. A game takes its randomness from its actions, as tabletop-api's table seeds its
    /// shuffle from the players, never from `random_get`, which only std's hash keys read: every
    /// instance of a module draws the same, so a replayed log shows what the live game did.
    wasi: be_wasm_pure_wasi::Wasi,
    /// What its log lines are prefixed with: the game's name once it has given it.
    name: String,
}

impl Presented {
    fn new(name: &str) -> Self {
        Self {
            command: Vec::new(),
            screen: None,
            wasi: be_wasm_pure_wasi::Wasi::new([0; 32]),
            name: match name {
                "" => "a game".to_owned(),
                name => name.to_owned(),
            },
        }
    }
}

impl host::Host for Presented {
    fn next(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.command)
    }

    fn present(&mut self, screen: Vec<u8>) {
        self.screen = Some(screen);
    }
}

/// A game paused in its call for the next command, which it wants written at `result`.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    result: i32,
}

impl fmt::Display for Waiting {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the game is waiting for the host")
    }
}

impl HostError for Waiting {}

impl Game {
    pub fn load(module: &[u8]) -> Result<Self, String> {
        let mut config = Config::default();
        config.consume_fuel(true);
        // Relaxed SIMD's results differ between machines, which a pure guest may not depend on.
        config.wasm_relaxed_simd(false);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, module)
            .map_err(|_| "This file is not a game module, or is damaged.".to_owned())?;
        let mut linker = Linker::<Presented>::new(&engine);
        linker
            .func_wrap(
                host::MODULE,
                host::names::NEXT,
                |result: i32| -> Result<(), Error> { Err(Error::host(Waiting { result })) },
            )
            .and_then(|linker| {
                linker.func_wrap(
                    host::MODULE,
                    host::names::PRESENT,
                    |caller: Caller<'_, Presented>, pointer: i32, length: i32| {
                        let memory = caller
                            .get_export("memory")
                            .and_then(Extern::into_memory)
                            .ok_or_else(|| Error::new("this game exports no memory"))?;
                        glue::host_present(&mut Called::new(caller, memory), pointer, length)
                            .map_err(Error::new)
                    },
                )
            })
            .map_err(|error| format!("the game host could not be set up: {error}"))?;
        answer_wasi(&mut linker)
            .map_err(|error| format!("the game host could not be set up: {error}"))?;
        let mut game = Self {
            engine,
            module,
            linker,
            name: String::new(),
        };
        game.name = game.ask_name()?;
        Ok(game)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn start(&self) -> Result<Session, String> {
        let (mut store, instance, memory) = self.instantiate()?;
        let play: TypedFunc<(), ()> = export(&store, &instance, program::PLAY)?;
        let realloc = export(&store, &instance, "cabi_realloc")?;
        let started = play.call_resumable(&mut store, ());
        let mut session = Session {
            store,
            memory,
            realloc,
            paused: None,
            played: Vec::new(),
            failure: None,
        };
        session.paused = Some(session.settle(started, "while setting up")?);
        Ok(session)
    }

    pub fn show(&self, actions: &[GameAction], player: Uuid) -> Result<GameScreen, String> {
        let mut session = self.start()?;
        for action in actions {
            session.play(action)?;
        }
        session.show(player)
    }

    fn ask_name(&self) -> Result<String, String> {
        let (mut store, instance, memory) = self.instantiate()?;
        let name: TypedFunc<(), i32> = export(&store, &instance, program::NAME)?;
        let answer = name
            .call(&mut store, ())
            .map_err(|error| format!("this game would not name itself: {error}"))?;
        let mut called = Called::new(&mut store, memory);
        let text = be_wasm_canonical::value::<8>(&mut called, answer as u32, 4)?;
        let word = |offset| u32::from_le_bytes(be_wasm_canonical::at(&text, offset));
        be_wasm_canonical::string(&mut called, word(0), word(4))
            .map_err(|error| format!("this game's name is not text: {error}"))
    }

    fn instantiate(&self) -> Result<(Store<Presented>, Instance, Memory), String> {
        let mut store = Store::new(&self.engine, Presented::new(&self.name));
        store
            .set_fuel(TURN_FUEL)
            .map_err(|error| format!("this game could not be given fuel: {error}"))?;
        let instance = self
            .linker
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|error| format!("this game would not start: {error}"))?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| "this game module exports no memory".to_owned())?;
        // Every host of a pure guest runs its constructors before it calls any other export.
        if let Ok(constructors) = instance.get_typed_func::<(), ()>(&store, "__wasm_call_ctors") {
            constructors
                .call(&mut store, ())
                .map_err(|error| format!("this game would not start: {error}"))?;
        }
        Ok((store, instance, memory))
    }
}

/// A game paused inside its one long `play` call (a wasmi resumable call), waiting for the
/// next move. `play` and `show` each get a fuel budget of their own, so a move that never
/// finishes fails alone however long the game has run. wasmi cannot copy a paused
/// instance, so looking back at a move or reopening a game replays the log into a fresh
/// session.
pub struct Session {
    store: Store<Presented>,
    memory: Memory,
    /// The game's `cabi_realloc`, by which it finds room for a command.
    realloc: TypedFunc<(i32, i32, i32, i32), i32>,
    paused: Option<TypedResumableCallHostTrap<()>>,
    played: Vec<GameAction>,
    failure: Option<String>,
}

impl Session {
    pub fn played(&self) -> &[GameAction] {
        &self.played
    }

    pub fn play(&mut self, action: &GameAction) -> Result<(), String> {
        let during = format!("on move {}", self.played.len() + 1);
        self.send(&Command::Play(action.clone()), &during)?;
        self.played.push(action.clone());
        Ok(())
    }

    pub fn show(&mut self, player: Uuid) -> Result<GameScreen, String> {
        self.store.data_mut().screen = None;
        self.send(&Command::Show(player), "while drawing the screen")?;
        let screen = self
            .store
            .data_mut()
            .screen
            .take()
            .ok_or_else(|| "this game answered without a screen".to_owned())?;
        be_wasm_schema::decode(&screen)
            .map_err(|error| format!("this game answered with nothing readable: {error}"))
    }

    fn send(&mut self, command: &Command, during: &str) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let sent = self.deliver(command, during);
        if let Err(failure) = &sent {
            self.failure = Some(failure.clone());
        }
        sent
    }

    fn deliver(&mut self, command: &Command, during: &str) -> Result<(), String> {
        let bytes = be_wasm_schema::encode(command)
            .map_err(|error| format!("the command could not be encoded: {error}"))?;
        self.store
            .set_fuel(TURN_FUEL)
            .map_err(|error| format!("this game could not be given fuel: {error}"))?;
        let paused = self
            .paused
            .take()
            .ok_or_else(|| "this game is not waiting for a move".to_owned())?;
        let waiting = *paused
            .host_error()
            .downcast_ref::<Waiting>()
            .ok_or_else(|| format!("this game stopped: {}", paused.host_error()))?;
        self.store.data_mut().command = bytes;
        self.answer(waiting)
            .map_err(|error| format!("this game could not take a command: {error}"))?;
        let resumed = paused.resume(&mut self.store, &[]);
        self.paused = Some(self.settle(resumed, during)?);
        Ok(())
    }

    /// Writes the game the command it waits for, through its `cabi_realloc`.
    fn answer(&mut self, waiting: Waiting) -> Result<(), String> {
        let mut called = Called::new(&mut self.store, self.memory);
        glue::host_next(&mut called, waiting.result)?;
        match called.owed.take() {
            Some(owed) => owed.pay(&mut Paying {
                called,
                realloc: &self.realloc,
            }),
            None => Ok(()),
        }
    }

    fn settle(
        &mut self,
        resumed: Result<TypedResumableCall<()>, Error>,
        during: &str,
    ) -> Result<TypedResumableCallHostTrap<()>, String> {
        match resumed {
            Ok(TypedResumableCall::HostTrap(paused)) => Ok(paused),
            Ok(TypedResumableCall::OutOfFuel(_)) => {
                Err(format!("this game ran out of fuel {during}"))
            }
            Ok(TypedResumableCall::Finished(())) => {
                Err("this game stopped taking moves".to_owned())
            }
            Err(error) => Err(format!("this game stopped: {error}")),
        }
    }
}

/// The game while a call of its is answered.
struct Called<S> {
    store: S,
    memory: Memory,
    handles: Handles,
    budget: Budget,
    owed: Option<Owed>,
}

impl<S> Called<S> {
    fn new(store: S, memory: Memory) -> Self {
        Self {
            store,
            memory,
            handles: Handles::default(),
            budget: Budget::default(),
            owed: None,
        }
    }
}

impl<S: AsContextMut<Data = Presented>> be_wasm_canonical::Memory for Called<S> {
    fn size(&mut self) -> u64 {
        self.memory.data_size(&self.store) as u64
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        let at = at as usize;
        into.copy_from_slice(&self.memory.data(&self.store)[at..at + into.len()]);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        let at = at as usize;
        self.memory.data_mut(&mut self.store)[at..at + bytes.len()].copy_from_slice(bytes);
    }
}

impl<S: AsContextMut<Data = Presented>> be_wasm_canonical::Guest for Called<S> {
    type Host = Presented;

    fn handles(&mut self) -> &mut Handles {
        &mut self.handles
    }

    fn budget(&mut self) -> &mut Budget {
        &mut self.budget
    }

    fn host<R>(
        &mut self,
        _: &'static str,
        call: impl FnOnce(&mut Presented) -> R,
    ) -> Result<R, String> {
        Ok(call(self.store.as_context_mut().data_mut()))
    }

    fn owe(&mut self, owed: Owed) {
        self.owed = Some(owed);
    }
}

/// The game while what it is owed is written, which its `cabi_realloc` finds room for.
struct Paying<'a, S> {
    called: Called<S>,
    realloc: &'a TypedFunc<(i32, i32, i32, i32), i32>,
}

impl<S: AsContextMut<Data = Presented>> be_wasm_canonical::Memory for Paying<'_, S> {
    fn size(&mut self) -> u64 {
        self.called.size()
    }

    fn read(&mut self, at: u32, into: &mut [u8]) {
        self.called.read(at, into);
    }

    fn write(&mut self, at: u32, bytes: &[u8]) {
        self.called.write(at, bytes);
    }
}

impl<S: AsContextMut<Data = Presented>> be_wasm_canonical::Realloc for Paying<'_, S> {
    fn realloc(&mut self, align: u32, size: u32) -> Result<u32, String> {
        self.realloc
            .call(&mut self.called.store, (0, 0, align as i32, size as i32))
            .map(|place| place as u32)
            .map_err(|error| error.to_string())
    }
}

/// A game's memory, as be-wasm-pure-wasi reads and writes it.
struct Bytes<'a>(&'a mut [u8]);

impl be_wasm_pure_wasi::Memory for Bytes<'_> {
    fn size(&self) -> usize {
        self.0.len()
    }

    fn read(&self, at: u32, length: u32) -> Result<Vec<u8>, String> {
        let start = at as usize;
        self.0
            .get(start..start.saturating_add(length as usize))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "the game named bytes outside its memory".to_owned())
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), String> {
        let start = at as usize;
        self.0
            .get_mut(start..start.saturating_add(bytes.len()))
            .ok_or_else(|| "the game named bytes outside its memory".to_owned())?
            .copy_from_slice(bytes);
        Ok(())
    }
}

fn answer_wasi(linker: &mut Linker<Presented>) -> Result<(), Error> {
    for name in be_wasm_pure_wasi::ANSWERED {
        let parameters = be_wasm_pure_wasi::parameters(name)
            .ok_or_else(|| Error::new(format!("{name} has no signature")))?
            .iter()
            .map(|word| match word {
                be_wasm_pure_wasi::Word::I32 => ValType::I32,
                be_wasm_pure_wasi::Word::I64 => ValType::I64,
            });
        let results: &[ValType] = match be_wasm_pure_wasi::returns_errno(name) {
            true => &[ValType::I32],
            false => &[],
        };
        let signature = FuncType::new(parameters, results.iter().copied());
        linker.func_new(
            be_wasm_pure_wasi::MODULE,
            name,
            signature,
            move |mut caller: Caller<'_, Presented>, parameters: &[Val], results: &mut [Val]| {
                let words: Vec<u64> = parameters
                    .iter()
                    .map(|value| match value {
                        Val::I32(word) => *word as u32 as u64,
                        Val::I64(word) => *word as u64,
                        _ => 0,
                    })
                    .collect();
                let memory = caller
                    .get_export("memory")
                    .and_then(Extern::into_memory)
                    .ok_or_else(|| Error::new("this game exports no memory"))?;
                let (bytes, presented) = memory.data_and_store_mut(&mut caller);
                let Presented {
                    wasi, name: game, ..
                } = presented;
                let errno = wasi
                    .call(name, &words, &mut Bytes(bytes), &mut |line| {
                        eprintln!("{game}: {line}")
                    })
                    .map_err(|stopped| Error::new(stopped.to_string()))?;
                if let Some(result) = results.first_mut() {
                    *result = Val::I32(errno);
                }
                Ok(())
            },
        )?;
    }
    Ok(())
}

fn export<Parameters: wasmi::WasmParams, Results: wasmi::WasmResults>(
    store: &Store<Presented>,
    instance: &Instance,
    name: &str,
) -> Result<TypedFunc<Parameters, Results>, String> {
    instance
        .get_typed_func(store, name)
        .map_err(|error| format!("this game module has no usable {name}: {error}"))
}

#[cfg(test)]
mod tests;
