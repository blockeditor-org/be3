//! What a sandbox does for whoever holds it, whichever guest that is: one set of checks, each run
//! by the guest that holds the sandbox. be-wasm-sandbox-host's tests and
//! be-wasm-root-web-testing's page run them as the root, in a task of their own, and have this
//! crate's guest run them (`command`) as an app they spawn and as an app's child, which the app
//! spawns.

use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    pin::pin,
    rc::Rc,
    task::Poll,
};

use be_wasm_ops::OpError;
use be_wasm_sandbox_api::sandbox::{
    Config, Grant, GrantName, Module, NamedModule, SandboxGrant, SiblingGrant,
    guest::{Instance, compile},
};

use crate::{ENTRY, reported};

/// The echo guest linked against the base library, among the modules a holder holds.
pub const ECHO: &str = "echo.wasm";

/// The echo guest as a pure guest, among the modules a holder holds.
pub const PURE: &str = "echo-pure.wasm";

/// How many instances a holder may have (`SandboxGrant::instances`).
pub const INSTANCES: u32 = 4;

/// The most memory they may hold together.
pub const MEMORY: u64 = 4 * LINKED;

/// A module linked against its libraries is given this much, as an app is.
const LINKED: u64 = 1 << 30;

const PURE_MEMORY: u64 = 16 << 20;

/// What the checks are run with.
#[derive(Clone)]
pub struct Given {
    /// Where a GET is answered 200.
    pub url: String,
    /// Where a WebSocket opens and hears nothing until it sends.
    pub socket: String,
    /// The bytes of `PURE`, which compile.
    pub module: Vec<u8>,
}

/// Every check, by its name.
pub const CHECKS: &[&str] = &[
    "compiles a module and talks to it",
    "spawns a module it holds by its name",
    "runs a module it holds as a pure guest",
    "spawns no module it does not hold",
    "hears why an instance stopped",
    "has as many instances as it may",
    "gives its instances the memory it may",
    "hands on less than it holds",
    "hands on what an instance is granted alone",
    "takes back what it granted an instance and those below it",
    "gives an instance no memory past its limit within a step",
    "shares files with an instance and those below it",
    "hears what an instance took in while its own work goes on",
    "has one instance serve another",
];

/// The command frame that has the guest run the check `name`, a holder `below` instances down
/// from it (`config`).
pub fn command(name: &str, below: u32, given: &Given) -> Vec<u8> {
    let words = format!("{below}\n{name}\n{}\n{}\n", given.url, given.socket);
    [crate::RUN, crate::CHECK, words.as_bytes(), &given.module].concat()
}

thread_local! {
    /// The instance that runs the checks for one asked to have a child do it, the same for each.
    static CHILD: RefCell<Option<Rc<Instance>>> = const { RefCell::new(None) };
}

/// Runs what `command` asked, `words` being what follows `CHECK`.
pub(crate) async fn asked(words: &[u8]) -> Result<String, String> {
    let mut parts = words.splitn(5, |byte| *byte == b'\n');
    let mut word = || {
        let word = parts.next().ok_or("the check's command is cut short")?;
        Ok::<_, String>(String::from_utf8_lossy(word).into_owned())
    };
    let below: u32 = word()?.parse().map_err(|_| "not a number")?;
    let (name, url, socket) = (word()?, word()?, word()?);
    let module = parts.next().ok_or("the check's command holds no module")?;
    let given = Given {
        url,
        socket,
        module: module.to_vec(),
    };
    match below.checked_sub(1) {
        None => run(&name, given).await?,
        Some(below) => {
            let child = CHILD.with_borrow_mut(|child| {
                Rc::clone(child.get_or_insert_with(|| {
                    Rc::new(Instance::new(
                        Module::Named(ENTRY.to_owned()),
                        config(below),
                    ))
                }))
            });
            let report = reported(&child, command(&name, below, &given)).await?;
            if report != PASSED {
                return Err(report);
            }
        }
    }
    Ok(PASSED.to_owned())
}

/// How often two instances are asked whether one settled as a call crosses between them, which
/// each time finds the two workers elsewhere in it.
const SETTLES: u32 = 20;

/// What the guest reports of a check that held.
pub const PASSED: &str = "passed";

/// How this guest is spawned to run the checks, or, `below` more than 0, to spawn a guest that
/// does so that many instances down: with what they need to be held, and for each instance
/// between room for it.
pub fn config(below: u32) -> Config {
    linked(vec![
        Grant::Net,
        Grant::Timers,
        Grant::Files("checks".to_owned()),
        Grant::Sandbox(SandboxGrant {
            modules: [ECHO, PURE, ENTRY].map(held).into(),
            instances: INSTANCES + below,
            memory: MEMORY + u64::from(below) * LINKED,
        }),
    ])
}

/// The module this guest holds as `name`, handed on by the same name.
fn held(name: &str) -> NamedModule {
    NamedModule {
        name: name.to_owned(),
        module: Module::Named(name.to_owned()),
    }
}

fn linked(grants: Vec<Grant>) -> Config {
    Config {
        name: "checked".to_owned(),
        memory_limit: LINKED,
        grants,
        between_passes: false,
        pure: None,
    }
}

/// A pure guest's.
pub fn pure() -> Config {
    Config {
        memory_limit: PURE_MEMORY,
        pure: Some([0; 32]),
        ..linked(Vec::new())
    }
}

fn spawn(name: &str, config: Config) -> Instance {
    Instance::new(Module::Named(name.to_owned()), config)
}

fn called(error: OpError) -> String {
    format!("{error:?}")
}

fn holds(holds: bool, why: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(why()) }
}

/// That `outcome` is a refusal that says `why`.
fn refused<T: std::fmt::Debug>(outcome: Result<T, String>, why: &str) -> Result<(), String> {
    holds(matches!(&outcome, Err(said) if said.contains(why)), || {
        format!("not refused for {why:?}, but {outcome:?}")
    })
}

/// Sends `instance`, an echo guest, `hello` and waits for it back.
pub(crate) async fn echoes(instance: &Instance) -> Result<(), String> {
    instance
        .send(vec![b"hello".to_vec()])
        .await
        .map_err(called)?;
    loop {
        let frames = instance.next().await.map_err(called)??;
        if frames.iter().any(|frame| frame == b"hello") {
            return Ok(());
        }
    }
}

/// Why `instance` stops.
async fn stops(instance: &Instance) -> Result<String, String> {
    loop {
        if let Err(why) = instance.next().await.map_err(called)? {
            return Ok(why);
        }
    }
}

async fn started(instance: &Instance) -> Result<Result<(), String>, String> {
    instance.started().await.map_err(called)
}

/// Sends `instance` a command (`crate::command`).
async fn tell(instance: &Instance, command: &str) -> Result<(), String> {
    let told = instance.send(vec![crate::command(command)]).await;
    told.map_err(called)
}

/// What an instance sends next is a report, `wanted`, and nothing else: no frame of what two
/// instances make of each other comes to their spawner.
async fn hears(instance: &Instance, wanted: &str) -> Result<(), String> {
    let frames = instance.next().await.map_err(called)??;
    let alone = matches!(&frames[..], [frame] if frame.starts_with(wanted.as_bytes()));
    holds(alone, || {
        let frames: Vec<_> = frames
            .iter()
            .map(|it| String::from_utf8_lossy(it))
            .collect();
        format!("not {wanted:?}, but {frames:?}")
    })
}

/// Runs the check `name` in the guest that holds the sandbox, or says how it does not hold.
pub async fn run(name: &str, given: Given) -> Result<(), String> {
    match name {
        "compiles a module and talks to it" => {
            let module = compile(given.module).await.map_err(called)??;
            echoes(&Instance::new(Module::Compiled(module), pure())).await?;
            let unknown = Instance::new(Module::Compiled([0; 32]), pure());
            refused(started(&unknown).await?, "compiled no module")?;
            let compiled = compile(b"no module".to_vec()).await.map_err(called)?;
            holds(compiled.is_err(), || {
                "what is no module compiled".to_owned()
            })
        }
        "spawns a module it holds by its name" => {
            let instance = spawn(ECHO, linked(Vec::new()));
            echoes(&instance).await?;
            started(&instance).await??;
            instance.settled().await.map_err(called)
        }
        "runs a module it holds as a pure guest" => {
            echoes(&spawn(PURE, pure())).await?;
            // Linked against a library and given a clock, which no pure guest is.
            let more = started(&spawn(ECHO, pure())).await?;
            holds(more.is_err(), || "a linked module ran as one".to_owned())?;
            let granted = Config {
                grants: vec![Grant::Timers],
                ..pure()
            };
            refused(started(&spawn(PURE, granted)).await?, "pure guest")
        }
        "spawns no module it does not hold" => {
            for name in ["nowhere.wasm", "../echo.wasm", "/echo.wasm", ""] {
                let instance = spawn(name, linked(Vec::new()));
                let started = started(&instance).await?;
                holds(started.is_err(), || format!("{name:?} started"))?;
                // It says why from then on, and takes what it is sent without a word.
                instance.send(vec![Vec::new()]).await.map_err(called)?;
                holds(stops(&instance).await? == started.unwrap_err(), || {
                    format!("{name:?} says otherwise from its next")
                })?;
            }
            Ok(())
        }
        "hears why an instance stopped" => {
            let instance = spawn(PURE, pure());
            instance
                .send(vec![b"panic".to_vec()])
                .await
                .map_err(called)?;
            refused(Err::<(), _>(stops(&instance).await?), "asked to panic")
        }
        "has as many instances as it may" => {
            let mut instances = Vec::new();
            for _ in 0..INSTANCES {
                let instance = spawn(PURE, pure());
                started(&instance).await??;
                instances.push(instance);
            }
            refused(started(&spawn(PURE, pure())).await?, "instances")?;
            refused(
                compile(given.module.clone()).await.map_err(called)?,
                "instances",
            )?;
            // One stopped in the middle of a step it would never end makes room.
            let hung = instances.pop().ok_or("no instances")?;
            hung.send(vec![b"hang".to_vec()]).await.map_err(called)?;
            drop(hung);
            started(&spawn(PURE, pure())).await??;
            compile(given.module).await.map_err(called)??;
            Ok(())
        }
        "gives its instances the memory it may" => {
            let of = |memory_limit| {
                let config = Config {
                    memory_limit,
                    ..pure()
                };
                spawn(PURE, config)
            };
            refused(started(&of(MEMORY + 1)).await?, "memory")?;
            // A guest that would outgrow its own part stops.
            let growing = of(PURE_MEMORY);
            growing.send(vec![b"grow".to_vec()]).await.map_err(called)?;
            stops(&growing).await?;
            // What stopped holds none of it.
            let most = of(MEMORY - LINKED);
            started(&most).await??;
            refused(started(&of(LINKED + 1)).await?, "memory")?;
            started(&of(LINKED)).await?
        }
        "hands on less than it holds" => {
            let grant = |instances, memory| {
                let modules = vec![NamedModule {
                    name: "handed".to_owned(),
                    module: Module::Named(PURE.to_owned()),
                }];
                spawn(
                    ENTRY,
                    linked(vec![Grant::Sandbox(SandboxGrant {
                        modules,
                        instances,
                        memory,
                    })]),
                )
            };
            // It takes one of the instances and its own memory itself.
            refused(started(&grant(INSTANCES, PURE_MEMORY)).await?, "instances")?;
            refused(started(&grant(1, MEMORY)).await?, "memory")?;
            let nowhere = SandboxGrant {
                modules: vec![held("../echo.wasm")],
                instances: 1,
                memory: PURE_MEMORY,
            };
            let nowhere = spawn(ENTRY, linked(vec![Grant::Sandbox(nowhere)]));
            holds(started(&nowhere).await?.is_err(), || {
                "it handed on a module it does not hold".to_owned()
            })?;

            let instance = grant(1, PURE_MEMORY);
            let ran = async |command: &str| reported(&instance, crate::command(command)).await;
            let answer = ran("pure handed").await?;
            holds(answer == "echoed hello", || answer)?;
            // Not by the name its spawner holds it by, nor another its spawner holds.
            for name in [PURE, ECHO] {
                refused(
                    Err::<(), _>(ran(&format!("pure {name}")).await?),
                    "handed no",
                )?;
            }
            let answer = ran("granting timers").await?;
            refused(Err::<(), _>(answer), "to grant")?;
            let answer = ran("hang handed").await?;
            holds(answer == "hanging", || answer)?;
            refused(Err::<(), _>(ran("pure handed").await?), "instances")
        }
        "hands on what an instance is granted alone" => {
            let instance = spawn(
                ENTRY,
                linked(vec![Grant::Timers, Grant::Files("kept".to_owned())]),
            );
            let ran = async |command: &str| reported(&instance, crate::command(command)).await;
            for (command, wanted) in [
                ("sleep 5", "slept"),
                ("file notes kept", "wrote kept"),
                (&format!("fetch {}", given.url), "failed Denied"),
            ] {
                let answer = ran(command).await?;
                holds(answer.starts_with(wanted), || {
                    format!("{command:?} answered {answer:?}")
                })?;
            }
            let other = spawn(ENTRY, linked(vec![Grant::Net]));
            let ran = async |command: &str| reported(&other, crate::command(command)).await;
            let answer = ran(&format!("fetch {}", given.url)).await?;
            holds(answer.starts_with("fetched 200"), || answer)?;
            let answer = ran("sleep 5").await?;
            holds(answer == "failed Denied", || answer)?;
            let answer = ran("file notes kept").await?;
            holds(answer.starts_with("failed"), || answer)
        }
        "takes back what it granted an instance and those below it" => {
            let sandbox = SandboxGrant {
                modules: vec![held(ENTRY)],
                instances: 1,
                memory: LINKED,
            };
            let instance = spawn(ENTRY, linked(vec![Grant::Sandbox(sandbox)]));
            let ran = async |command: &str| reported(&instance, crate::command(command)).await;
            let fetch = format!("fetch {}", given.url);
            let below = format!("below net {fetch}");
            let answer = ran(&fetch).await?;
            holds(answer == "failed Denied", || answer)?;
            instance.grant(Grant::Net).await.map_err(called)??;
            for command in [&fetch, &below] {
                let answer = ran(command).await?;
                holds(answer.starts_with("fetched 200"), || {
                    format!("granted the network, {command:?} answered {answer:?}")
                })?;
            }
            // Both wait on a socket as the network is taken back.
            let answer = ran(&format!("below net hold {}", given.socket)).await?;
            holds(answer == "holding", || answer)?;
            let listens = crate::command("below net hear");
            instance.send(vec![listens]).await.map_err(called)?;
            instance.revoke(GrantName::Net).await.map_err(called)??;
            let ended = crate::heard(&instance).await?;
            refused(Err::<(), _>(ended), "Denied")?;
            for command in [&fetch, &below] {
                let answer = ran(command).await?;
                holds(answer == "failed Denied", || {
                    format!("with the network taken back, {command:?} answered {answer:?}")
                })?;
            }
            // The clock, its files and its device it has as it starts, or never.
            let timers = instance.grant(Grant::Timers).await.map_err(called)?;
            refused(timers, "as an instance starts")?;
            let timers = instance.revoke(GrantName::Timers).await.map_err(called)?;
            refused(timers, "as an instance starts")?;
            // Its sandbox taken back stops what it spawned, and what that had is its spawner's.
            let others: Vec<Instance> = (0..INSTANCES - 2).map(|_| spawn(PURE, pure())).collect();
            for other in &others {
                started(other).await??;
            }
            refused(started(&spawn(PURE, pure())).await?, "instances")?;
            instance
                .revoke(GrantName::Sandbox)
                .await
                .map_err(called)??;
            started(&spawn(PURE, pure())).await?
        }
        "gives an instance no memory past its limit within a step" => {
            let config = Config {
                memory_limit: LINKED / 8,
                ..linked(vec![Grant::Timers])
            };
            let growing = spawn(ENTRY, config);
            started(&growing).await??;
            for (bytes, wanted) in [(LINKED / 8, "found no room"), (1 << 20, "grew")] {
                let grow = crate::command(&format!("grow {bytes}"));
                let grew = reported(&growing, grow).await?;
                holds(grew == wanted, || {
                    format!("asked for {bytes} bytes: {grew}")
                })?;
            }
            Ok(())
        }
        "shares files with an instance and those below it" => {
            let sandbox = SandboxGrant {
                modules: vec![held(ENTRY)],
                instances: 1,
                memory: LINKED,
            };
            let grants = vec![
                Grant::Files("shared".to_owned()),
                Grant::Sandbox(sandbox.clone()),
            ];
            let instance = spawn(ENTRY, linked(grants));
            let ran = async |command: &str| reported(&instance, crate::command(command)).await;
            // Each holds the file open while the other writes and reads it, and the one below
            // reaches nothing of its spawner's but the directory it was handed.
            for (command, wanted) in [
                ("below files file notes below", "wrote below"),
                ("below files open notes", "open"),
                ("read below/notes", "read below"),
                ("open below/notes", "open"),
                ("file below/notes above", "wrote above"),
                ("below files read notes", "read above"),
                ("file secret kept", "wrote kept"),
            ] {
                let answer = ran(command).await?;
                holds(answer == wanted, || {
                    format!("{command:?} answered {answer:?}")
                })?;
            }
            let answer = ran("below files read ../secret").await?;
            holds(answer.starts_with("failed"), || {
                format!("it read its spawner's: {answer}")
            })?;
            // So does one spawned with a sandbox given while its spawner runs.
            let grant = Grant::Sandbox(sandbox);
            instance.revoke(grant.name()).await.map_err(called)??;
            instance.grant(grant).await.map_err(called)??;
            for (command, wanted) in [
                ("let-go", "let go"),
                ("below files read notes", "read above"),
            ] {
                let answer = ran(command).await?;
                holds(answer == wanted, || {
                    format!("given its sandbox anew, {command:?} answered {answer:?}")
                })?;
            }
            Ok(())
        }
        "hears what an instance took in while its own work goes on" => {
            let server = spawn(ENTRY, linked(Vec::new()));
            let holder = spawn(ENTRY, linked(Vec::new()));
            let shelf = Grant::Sibling(SiblingGrant {
                name: "shelf".to_owned(),
                server: server.op(),
            });
            holder.grant(shelf).await.map_err(called)??;
            tell(&server, "serve shelf").await?;
            tell(&server, "toil").await?;
            hears(&server, "toiling").await?;
            tell(&holder, "shelve-last shelf").await?;
            hears(&holder, "asked").await?;
            let mut settled = pin!(server.settled());
            let mut taken_in = pin!(server.taken_in());
            let settled = poll_fn(|cx| match settled.as_mut().poll(cx) {
                Poll::Ready(_) => Poll::Ready(true),
                Poll::Pending => taken_in.as_mut().poll(cx).map(|_| false),
            });
            holds(!settled.await, || "it settled while it works on".to_owned())
        }
        "has one instance serve another" => {
            let [holder, other, server] =
                [(); 3].map(|()| spawn(ENTRY, linked(vec![Grant::Timers])));
            let shelf = |name: &str, server: u64| {
                Grant::Sibling(SiblingGrant {
                    name: name.to_owned(),
                    server,
                })
            };
            let grant = |name, server| holder.grant(shelf(name, server));
            let shelved = || GrantName::Sibling("shelf".to_owned());
            let ran = async |command: &str, wanted: &str| {
                tell(&holder, command).await?;
                hears(&holder, wanted).await
            };

            ran("cover shelf Emma", "failed Denied").await?;
            ran("let-go-of shelf", "let go").await?;
            // As one granted nothing at all: its spawner sees no call of it.
            let bare = spawn(ENTRY, linked(Vec::new()));
            tell(&bare, "cover shelf Emma").await?;
            hears(&bare, "failed Denied").await?;
            drop(bare);
            // A call made before the other serves it waits for it to, and is no work of theirs.
            grant("shelf", server.op()).await.map_err(called)??;
            tell(&holder, "cover shelf Emma").await?;
            holder.settled().await.map_err(called)?;
            server.settled().await.map_err(called)?;
            tell(&server, "serve shelf").await?;
            hears(&holder, "covers Emma").await?;
            ran(
                "pages shelf",
                &format!("heard {} pages", crate::shelf::PAGES),
            )
            .await?;
            ran("nap shelf", "slept").await?;
            // It settles once what it asked of the other is answered and its report sent.
            for _ in 0..SETTLES {
                tell(&holder, "cover shelf Emma").await?;
                let mut reported = pin!(holder.next());
                let mut settled = pin!(holder.settled());
                let early = poll_fn(|cx| match reported.as_mut().poll(cx) {
                    Poll::Ready(_) => Poll::Ready(false),
                    Poll::Pending => settled.as_mut().poll(cx).map(|_| true),
                });
                holds(!early.await, || {
                    "settled while a call crossed between two instances".to_owned()
                })?;
            }
            // The same instance serves another too.
            other
                .grant(shelf("second", server.op()))
                .await
                .map_err(called)??;
            tell(&server, "serve second").await?;
            tell(&other, "cover second Emma").await?;
            hears(&other, "covers Emma").await?;
            tell(&other, "restock second").await?;
            // By a name of its own at both, and only one that runs, to another.
            let again = grant("shelf", server.op()).await.map_err(called)?;
            refused(again, "already")?;
            let back = server.grant(shelf("shelf", holder.op())).await;
            refused(back.map_err(called)?, "already")?;
            let itself = grant("own", holder.op()).await.map_err(called)?;
            refused(itself, "not itself")?;
            let pure = spawn(PURE, pure());
            started(&pure).await??;
            refused(
                grant("pure", pure.op()).await.map_err(called)?,
                "pure guest",
            )?;
            drop(pure);
            let early = spawn(ENTRY, linked(vec![shelf("early", server.op())]));
            refused(started(&early).await?, "was spawned")?;
            drop(early);

            // Taken back while a call waits: it ends at both, and so does what is asked of a
            // resource it opened under it.
            ran("read-book shelf 0", "read it").await?;
            tell(&holder, "restock shelf").await?;
            ran("cover shelf Persuasion", "covers Persuasion").await?;
            holder.revoke(shelved()).await.map_err(called)??;
            hears(&holder, "failed Denied").await?;
            hears(&server, "served, 1 waiting: the grant was taken back").await?;
            ran("cover shelf Emma", "failed Denied").await?;
            ran("read-book shelf 0", "failed Denied").await?;
            ran("let-go-of shelf", "let go").await?;
            // The other holder's goes on, until it stops.
            tell(&other, "cover second Emma").await?;
            hears(&other, "covers Emma").await?;
            tell(&other, "panic").await?;
            hears(&server, "served, 1 waiting: the grant was taken back").await?;
            // What the holder had sent by the last its spawner heard of it still arrives, though it
            // is taken back at once.
            for _ in 0..SETTLES {
                grant("shelf", server.op()).await.map_err(called)??;
                tell(&server, "serve shelf").await?;
                ran("shelve-last shelf", "asked").await?;
                holder.revoke(shelved()).await.map_err(called)??;
                hears(&server, "served, 1 waiting: the grant was taken back").await?;
                ran("let-go-of shelf", "let go").await?;
            }
            // Let go of by the one that serves it, after a resource the holder opened under it.
            grant("shelf", server.op()).await.map_err(called)??;
            tell(&server, "serve shelf").await?;
            ran("cover shelf Emma", "covers Emma").await?;
            ran("read-book shelf 1", "no page").await?;
            ran("read-book shelf 0", "failed Canceled").await?;
            tell(&holder, "restock shelf").await?;
            tell(&server, "let-go-of shelf").await?;
            hears(&server, "let go").await?;
            hears(&holder, "failed Denied").await?;
            ran("let-go-of shelf", "let go").await?;
            holder.revoke(shelved()).await.map_err(called)??;

            // What was on its way to one that let go is no work of either's, whether it let go
            // before it answered or after.
            grant("shelf", server.op()).await.map_err(called)??;
            tell(&server, "serve shelf").await?;
            ran("cover shelf Emma", "covers Emma").await?;
            tell(&server, "let-go-of shelf").await?;
            tell(&holder, "cover shelf Emma").await?;
            holder.settled().await.map_err(called)?;
            server.settled().await.map_err(called)?;
            hears(&server, "let go").await?;
            let said = crate::heard(&holder).await?;
            holds(["covers Emma", "failed Denied"].contains(&&*said), || {
                format!("of one let go of, {said:?}")
            })?;
            ran("let-go-of shelf", "let go").await?;
            holder.revoke(shelved()).await.map_err(called)??;

            // Either of the two stopping takes it back.
            grant("shelf", server.op()).await.map_err(called)??;
            tell(&server, "serve shelf").await?;
            ran("cover shelf Emma", "covers Emma").await?;
            tell(&holder, "restock shelf").await?;
            tell(&server, "panic").await?;
            hears(&holder, "failed Denied").await?;
            ran("let-go-of shelf", "let go").await?;
            drop(server);
            // What was on its way to one that stopped is no work of the other's, whether it
            // stopped before it answered or after.
            let doomed = spawn(ENTRY, linked(Vec::new()));
            grant("doomed", doomed.op()).await.map_err(called)??;
            tell(&doomed, "serve doomed").await?;
            ran("cover doomed Emma", "covers Emma").await?;
            tell(&doomed, "panic").await?;
            tell(&holder, "cover doomed Emma").await?;
            holder.settled().await.map_err(called)?;
            let said = crate::heard(&holder).await?;
            holds(["covers Emma", "failed Denied"].contains(&&*said), || {
                format!("of one that stopped, {said:?}")
            })?;
            ran("let-go-of doomed", "let go").await?;
            drop(doomed);
            let server = spawn(ENTRY, linked(Vec::new()));
            grant("shelf", server.op()).await.map_err(called)??;
            tell(&server, "serve shelf").await?;
            ran("cover shelf Emma", "covers Emma").await?;
            tell(&holder, "restock shelf").await?;
            ran("cover shelf Emma", "covers Emma").await?;
            drop(holder);
            hears(&server, "served, 1 waiting: the grant was taken back").await?;
            // So does what one had sent that is stopped as its spawner hears of it, though the other
            // has yet to start: on the web, what waits at a port outlives the worker that sent it.
            for running in [true, false].repeat(3) {
                let holder = spawn(ENTRY, linked(Vec::new()));
                started(&holder).await??;
                let late = (!running).then(|| spawn(ENTRY, linked(Vec::new())));
                let server = late.as_ref().unwrap_or(&server);
                holder
                    .grant(shelf("shelf", server.op()))
                    .await
                    .map_err(called)??;
                tell(server, "serve shelf").await?;
                tell(&holder, "shelve-last shelf").await?;
                hears(&holder, "asked").await?;
                drop(holder);
                hears(server, "served, 1 waiting: the grant was taken back").await?;
            }
            Ok(())
        }
        _ => Err(format!("no check is named {name:?}")),
    }
}
