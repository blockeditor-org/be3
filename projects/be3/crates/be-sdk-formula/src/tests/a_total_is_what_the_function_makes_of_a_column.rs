use super::*;
use crate::Function;

#[test]
fn a_total_is_what_the_function_makes_of_a_column() {
    let column = || {
        vec![
            Value::Number(2.0),
            Value::Blank,
            Value::Text("none".to_owned()),
            Value::Number(4.0),
        ]
    };
    let total = |function: Function, of: Vec<Value>| told(&function.over(of));
    assert_eq!(total(Function::Sum, column()), "6");
    assert_eq!(total(Function::Average, column()), "3");
    assert_eq!(total(Function::Min, column()), "2");
    assert_eq!(total(Function::Count, column()), "3");
    assert_eq!(
        Function::Sum.over(vec![Value::Number(1.0), Value::Error(Error::Zero)]),
        Value::Error(Error::Zero)
    );
}
