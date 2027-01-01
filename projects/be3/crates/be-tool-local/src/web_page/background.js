// The colour the app's window last had, if this browser kept it, else the system's theme's.
{
    let kept = "";
    try {
        kept = localStorage.getItem("be-background") ?? "";
    } catch {}
    const [red, green, blue] = kept.match(/\d+/g)?.map(Number) ?? [];
    const root = document.documentElement;
    if (blue !== undefined) {
        root.style.background = `rgb(${red},${green},${blue})`;
        root.dataset.theme = red + green + blue > 382 ? "light" : "dark";
    } else {
        root.dataset.theme = matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
    }
    // What the system draws around the page takes it too, from the start.
    addEventListener("DOMContentLoaded", () => {
        document.querySelector("meta[name=theme-color]").content = getComputedStyle(root).backgroundColor;
    });
}
