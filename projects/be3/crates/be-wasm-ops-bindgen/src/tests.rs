use super::*;

mod a_resource_named_as_a_watch_without_a_watchs_shape_is_refused;
mod a_sync_func_outside_a_local_interface_is_refused;
mod bytes_are_encoded_whole_in_every_position;
mod only_a_call_taking_a_secret_zeroes_its_arguments;
mod standing_names_a_function_by_its_package_and_never_one_standing_already;

fn generated(wit: &str, network: bool) -> Result<String, String> {
    let mut resolve = Resolve::new();
    let package = resolve
        .push_str("test.wit", wit)
        .map_err(|error| format!("{error:#}"))?;
    let options = Options {
        world: "test".to_owned(),
        network,
        ..Options::default()
    };
    Generator::generate(options, resolve, package).map(|tokens| tokens.to_string())
}
