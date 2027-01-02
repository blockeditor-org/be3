use super::Arguments;

fn given(arguments: &[&str]) -> Arguments {
    Arguments::new(arguments.iter().map(|&given| given.to_owned()).collect())
}

mod arguments_are_taken_by_name_then_in_order_and_the_rest_refused;
