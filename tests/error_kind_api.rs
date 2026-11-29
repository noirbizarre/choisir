use choisir::{Error, ErrorKind};
use miette::Diagnostic;
use std::{collections::HashSet, error::Error as StdError, fmt, io};

const PRIVATE: &str = "private-payload-sentinel-48b9";

struct Case {
    error: Error,
    kind: ErrorKind,
    message: &'static str,
    code: &'static str,
    help: &'static str,
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    cases.extend([
        Case { error: Error::LifecycleAcquisition(PRIVATE.into()), kind: ErrorKind::LifecycleAcquisition,
            message: "could not acquire the prompt lifecycle guard", code: "choisir::lifecycle::acquire",
            help: "Check the application's pause/acquisition callback and retry; finish acquisition before starting another prompt." },
        Case { error: Error::Empty, kind: ErrorKind::Empty, message: "the selection has no options",
            code: "choisir::selection::empty", help: "Add at least one item." },
        Case { error: Error::Configuration(PRIVATE.into()), kind: ErrorKind::Configuration,
            message: "invalid selection configuration", code: "choisir::selection::configuration",
            help: "Check original item indices and selection bounds." },
        Case { error: Error::InputConfiguration(PRIVATE.into()), kind: ErrorKind::InputConfiguration,
            message: "invalid input configuration", code: "choisir::input::configuration",
            help: "Use ordered inclusive bounds with minimum <= maximum and, with regex enabled, a valid Rust regex pattern." },
        Case { error: Error::Cancelled, kind: ErrorKind::Cancelled, message: "prompt cancelled",
            code: "choisir::selection::cancelled", help: "Retry the prompt or use interact_opt to handle cancellation." },
        Case { error: Error::NotTerminal, kind: ErrorKind::NotTerminal, message: "prompt output is not an interactive terminal",
            code: "choisir::terminal::unattended", help: "Run in a terminal, or pass an attended console::Term to interact_on." },
        Case { error: io::Error::other(PRIVATE).into(), kind: ErrorKind::Io,
            message: "terminal interaction failed", code: "choisir::error::io", help: "Check terminal availability and retry." },
        Case { error: fmt::Error.into(), kind: ErrorKind::Theme, message: "Dialoguer theme formatting failed",
            code: "choisir::terminal::theme", help: "Check the custom Theme implementation." },
    ]);
    #[cfg(feature = "testing")]
    cases.extend([
        Case { error: Error::ScriptExhausted, kind: ErrorKind::ScriptExhausted, message: "scripted session exhausted",
            code: "choisir::testing::exhausted", help: "Add the missing acceptance/cancellation keys, accounting for validation retries and ignored keys." },
        Case { error: Error::ScriptConfiguration(PRIVATE.into()), kind: ErrorKind::ScriptConfiguration,
            message: "invalid scripted session configuration", code: "choisir::testing::configuration",
            help: "Use positive dimensions and 1-based operation occurrences with distinct failure targets." },
        Case { error: Error::ScriptStepsRemaining { remaining: usize::MAX }, kind: ErrorKind::ScriptStepsRemaining,
            message: "scripted session has unread steps", code: "choisir::testing::remaining_steps",
            help: "Use remaining steps in the next prompt, or remove events after early acceptance." },
    ]);
    cases
}

#[test]
fn every_error_has_an_owned_payload_free_kind_and_unchanged_diagnostic_code_and_help() {
    let mut kinds = HashSet::new();
    for case in cases() {
        let kind = case.error.kind();
        assert_eq!(kind, case.kind);
        assert!(kinds.insert(kind));
        assert_eq!(case.error.code().unwrap().to_string(), case.code);
        assert_eq!(case.error.help().unwrap().to_string(), case.help);
        drop(case.error);
        // Kinds retain neither the error nor any source/payload, so safe formatting outlives it.
        assert_eq!(kind.to_string(), case.message);
        assert!(!kind.to_string().contains(PRIVATE));
        assert!(!format!("{kind:?}").contains(PRIVATE));
    }
    assert_eq!(kinds.len(), if cfg!(feature = "testing") { 11 } else { 8 });
}

#[test]
fn hostile_io_display_debug_and_source_hooks_are_never_called_by_kind_or_its_formatting() {
    struct Hostile;
    impl fmt::Debug for Hostile {
        fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
            panic!("underlying Debug must not run")
        }
    }
    impl fmt::Display for Hostile {
        fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
            panic!("underlying Display must not run")
        }
    }
    impl StdError for Hostile {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            panic!("underlying source must not run")
        }
    }
    // Construct directly: scripted fault registration intentionally formats its diagnostic at registration.
    let error = Error::Io(io::Error::other(Hostile));
    let kind = error.kind();
    assert_eq!(kind, ErrorKind::Io);
    assert_eq!(format!("{kind}"), "terminal interaction failed");
    assert_eq!(format!("{kind:?}"), "Io");
    assert_eq!(format!("{kind:#?}"), "Io");
}

#[test]
fn classification_is_structural_and_cancellation_never_absorbs_other_failures() {
    const fn classify(error: &Error) -> ErrorKind {
        error.kind()
    }
    assert_eq!(classify(&Error::Cancelled), ErrorKind::Cancelled);
    assert_eq!(Error::NotTerminal.kind(), ErrorKind::NotTerminal);
    assert_ne!(Error::Cancelled.kind(), Error::NotTerminal.kind());
    for message in [
        "prompt cancelled",
        "not an interactive terminal",
        "permission denied",
    ] {
        assert_eq!(Error::Io(io::Error::other(message)).kind(), ErrorKind::Io);
        assert_eq!(
            Error::Configuration(message.into()).kind(),
            ErrorKind::Configuration
        );
        assert_eq!(
            Error::InputConfiguration(message.into()).kind(),
            ErrorKind::InputConfiguration
        );
        assert_eq!(
            Error::LifecycleAcquisition(message.into()).kind(),
            ErrorKind::LifecycleAcquisition
        );
    }
    #[cfg(feature = "testing")]
    {
        assert_ne!(Error::ScriptExhausted.kind(), ErrorKind::Cancelled);
        assert_ne!(Error::ScriptExhausted.kind(), ErrorKind::NotTerminal);
        let kind = Error::ScriptStepsRemaining {
            remaining: usize::MAX,
        }
        .kind();
        assert_eq!(kind.to_string(), "scripted session has unread steps");
        assert_eq!(format!("{kind:?}"), "ScriptStepsRemaining");
    }
}

#[test]
fn detailed_display_debug_and_io_source_chains_remain_available_for_trusted_debugging() {
    #[derive(Debug)]
    struct Leaf;
    impl fmt::Display for Leaf {
        fn fmt(&self, writer: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(writer, "leaf:{PRIVATE}")
        }
    }
    impl StdError for Leaf {}
    static LEAF: Leaf = Leaf;
    struct Payload;
    impl fmt::Debug for Payload {
        fn fmt(&self, writer: &mut fmt::Formatter<'_>) -> fmt::Result {
            writer.debug_tuple("Payload").field(&PRIVATE).finish()
        }
    }
    impl fmt::Display for Payload {
        fn fmt(&self, writer: &mut fmt::Formatter<'_>) -> fmt::Result {
            writer.write_str(PRIVATE)
        }
    }
    impl StdError for Payload {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            Some(&LEAF)
        }
    }

    let error = Error::Io(io::Error::other(Payload));
    assert!(error.to_string().contains(PRIVATE));
    assert!(format!("{error:?}").contains(PRIVATE));
    let outer_source = error.source().unwrap();
    let io = outer_source.downcast_ref::<io::Error>().unwrap();
    assert!(io.get_ref().unwrap().downcast_ref::<Payload>().is_some());
    let mut source = Some(outer_source);
    let mut reached_leaf = false;
    while let Some(current) = source {
        reached_leaf |= current.is::<Leaf>();
        source = current.source();
    }
    assert!(reached_leaf);
    for error in [
        Error::Configuration(PRIVATE.into()),
        Error::InputConfiguration(PRIVATE.into()),
        Error::LifecycleAcquisition(PRIVATE.into()),
    ] {
        assert!(error.to_string().contains(PRIVATE));
        assert!(format!("{error:?}").contains(PRIVATE));
    }
}
