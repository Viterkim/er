use super::{anyhow, er, eros, error_stack, exn, rootcause, snafu, thiserror};
use crate::payload::Port;
use std::error::Error;

fn sources(error: &(dyn Error + 'static)) -> Vec<String> {
    std::iter::successors(Some(error), |&error| error.source())
        .map(ToString::to_string)
        .collect()
}

#[test]
fn same_errors() {
    let expected: Vec<_> = (37..=45)
        .rev()
        .map(|port| format!("port {port} is busy"))
        .collect();

    let error = thiserror::layer8::<Port>(37, true).unwrap_err();
    assert_eq!(sources(&error), expected);

    let error = snafu::layer8::<Port>(37, true).unwrap_err();
    assert_eq!(sources(&error), expected);

    let error = anyhow::layer8::<Port>(37, true).unwrap_err();
    assert_eq!(sources(error.as_ref()), expected);

    let error = eros::layer8::<Port>(37, true).unwrap_err();
    let mut messages: Vec<_> = error
        .contexts()
        .rev()
        .map(|context| context.value().to_string())
        .collect();
    messages.push(error.inner().to_string());
    assert_eq!(messages, expected);

    let error = exn::layer8::<Port>(37, true).unwrap_err();
    let messages: Vec<_> =
        std::iter::successors(Some(error.frame()), |frame| frame.children().first())
            .map(|frame| frame.error().to_string())
            .collect();
    assert_eq!(messages, expected);

    let error = error_stack::layer8::<Port>(37, true).unwrap_err();
    let messages: Vec<_> = error
        .frames()
        .filter_map(|frame| frame.downcast_ref::<Port>())
        .map(ToString::to_string)
        .collect();
    assert_eq!(messages, expected);

    let error = rootcause::layer8::<Port>(37, true).unwrap_err();
    let messages: Vec<_> = error
        .iter_reports()
        .map(|report| report.format_current_context().to_string())
        .collect();
    assert_eq!(messages, expected);

    let tree = er::port::layer8::<Port>(37, true).unwrap_err();
    let ports: Vec<_> = tree
        .er_walk_tree()
        .filter_map(|row| row.as_error())
        .map(
            |entry| match entry.error.downcast_ref::<er::port::PortErr>() {
                Some(error) => format!("port {} is busy", error.port),
                None => entry.error.to_string(),
            },
        )
        .collect();
    assert_eq!(ports, expected);
}
