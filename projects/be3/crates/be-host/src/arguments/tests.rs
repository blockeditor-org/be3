use super::*;

mod desktop_runs_everywhere_and_on_the_displays_only_on_linux;
mod root_names_the_module_that_runs_as_the_root;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}
