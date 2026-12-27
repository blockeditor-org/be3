use beui_html::elements as html;
use beui_html::{Children, Node, Script, Stylesheet, render, view};

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Page {
    Host,
    PaintReview,
    /// A program whose main is beui_host_window::main!, by its module's name.
    Program(String),
}

pub fn main(args: Vec<String>) -> std::process::ExitCode {
    let usage = "usage: web-page host|paint-review|program MODULE OUTPUT";
    let (kind, rest) = match args.first().map(String::as_str) {
        Some("host") => (Page::Host, &args[1..]),
        Some("paint-review") => (Page::PaintReview, &args[1..]),
        Some("program") => (Page::Program(args.get(1).expect(usage).clone()), &args[2..]),
        _ => panic!("{usage}"),
    };
    let html = page(kind, None);
    std::fs::write(rest.first().expect(usage), html).expect("write HTML");
    std::process::ExitCode::SUCCESS
}

const STYLES: &str = "
html {
    --background: #0e1117;
    --text: #e6ebf3;
    --muted: #8d99ae;
    --accent: #5289ff;
    --track: #303949;
    background: var(--background);
}
html[data-theme=light] {
    --background: #f3f5f8;
    --text: #181d26;
    --muted: #5c6678;
    --accent: #2563eb;
    --track: #c4cbd7;
}
html, body {
    margin: 0;
    height: 100%;
    overflow: hidden;
    color: var(--text);
    font-family: system-ui, sans-serif;
}
body {
    background: inherit;
}
#app, #review {
    width: 100%;
    height: 100%;
}
#apps {
    position: fixed;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
}
#apps canvas {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
}
#layers {
    position: fixed;
    inset: 0;
    z-index: 2;
    overflow: hidden;
    pointer-events: none;
}
#layers canvas {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
    pointer-events: none;
}
#host {
    position: relative;
    z-index: 1;
    display: block;
    width: 100%;
    height: 100%;
}
#status {
    position: absolute;
    inset: 0;
    z-index: 3;
    background: inherit;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1rem;
}
#status[hidden] {
    display: none;
}
.detail {
    max-width: 40rem;
    font-size: .875rem;
    color: var(--muted);
    white-space: pre-wrap;
}
.bar {
    width: 40px;
    height: 6px;
    border-radius: 3px;
    background: var(--track);
    animation: bar-comes 0s 1s both;
}
.bar div {
    width: 35%;
    height: 100%;
    border-radius: 3px;
    background: var(--accent);
    animation: bar-sweeps 1.2s linear 1s infinite;
}
@keyframes bar-comes {
    from { visibility: hidden; }
}
@keyframes bar-sweeps {
    from { transform: translateX(0); }
    to { transform: translateX(26px); }
}
@media (prefers-reduced-motion: reduce) {
    .bar div { animation: none; transform: translateX(13px); }
}
";

pub(crate) fn page(kind: Page, base: Option<String>) -> String {
    render(|| {
        let base: Children<Node> = match base {
            Some(href) => view! {
                <html::Base href={href} />
            }
            .into(),
            None => view! {},
        };
        let program_js;
        let (title, imports, js, content) = match &kind {
            Page::Program(module) => {
                program_js = include_str!("web_page/program.js").replace("__MODULE__", module);
                (
                    module.as_str(),
                    include_str!("web_page/program.json"),
                    program_js.as_str(),
                    Children::<Node>::from(view! {
                        <html::Div id="app" />
                    }),
                )
            }
            Page::PaintReview => (
                "Paintings",
                include_str!("web_page/paint_review.json"),
                include_str!("web_page/paint_review.js"),
                Children::<Node>::from(view! {
                    <html::Div id="review" />
                }),
            ),
            Page::Host => (
                "be-host",
                include_str!("web_page/host.json"),
                include_str!("web_page/host.js"),
                view! {
                    <html::Div id="apps" />
                    <html::Canvas id="host" />
                    <html::Div id="layers" />
                },
            ),
        };
        let status = if kind != Page::Host {
            view! {
                <html::Div id="status" style="white-space: pre-wrap">"Loading…"</html::Div>
            }
        } else {
            view! {
                <html::Div
                    id="status"
                    style="flex-direction: column; gap: .75rem; text-align: center"
                >
                    <html::Div class="bar" role="progressbar">
                        <html::Div />
                    </html::Div>
                </html::Div>
            }
        };
        view! {
            <html::Html lang="en">
                <html::Head>
                    {base}
                    <html::Meta charset="utf-8" />
                    <html::Meta
                        name="viewport"
                        content="width=device-width, initial-scale=1, user-scalable=no, interactive-widget=resizes-content"
                    />
                    <html::Title>{title}</html::Title>
                    <Stylesheet css={STYLES.to_string()} />
                    <Script
                        kind="text/javascript"
                        source={include_str!("web_page/background.js")}
                    />
                    <Script kind="importmap" source={imports} />
                </html::Head>
                <html::Body>
                    {content}
                    {status}
                    <Script kind="module" source={js} />
                </html::Body>
            </html::Html>
        }
    })
}
