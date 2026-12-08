use super::*;

/// `job`'s `--profile` and `--force` say how programs are written: given
/// without `--post` or `--out`, they are a usage error.
#[test]
fn writing_flags_need_writing() {
    for flags in [&["--force"][..], &["--profile", "grbl"]] {
        let mut args = vec!["camcraft", "job", "j.camcraft"];
        args.extend_from_slice(flags);
        let refused = Cli::try_parse_from(&args).unwrap_err();
        assert_eq!(
            refused.kind(),
            clap::error::ErrorKind::MissingRequiredArgument,
            "{flags:?}"
        );
        for writing in [&["--post"][..], &["--out", "nc"]] {
            let mut args = args.clone();
            args.extend_from_slice(writing);
            assert!(Cli::try_parse_from(&args).is_ok(), "{args:?}");
        }
    }
}

/// Every strategy `--strategy` offers is the 3D finishing strategy a job
/// file calls by the same name: kept to a boundary, and cutting to size.
#[test]
fn every_strategy_flag_is_a_finishing_strategy() {
    for arg in StrategyArg::value_variants() {
        let spec = arg.spec().unwrap();
        assert_eq!(spec.name(), arg.to_possible_value().unwrap().get_name());
        assert!(spec.uses().boundary);
        assert_eq!(spec.default_stock_to_leave().radial, 0.0);
    }
}

/// `--strategy`'s help lists the strategies reviewed first, the 3D
/// spiral and contour today, and marks each of the rest untested, every
/// one of which it still takes.
#[test]
fn the_strategy_flag_lists_the_reviewed_first() {
    let listed: Vec<(String, bool)> = StrategyArg::value_variants()
        .iter()
        .map(|a| {
            let v = a.to_possible_value().unwrap();
            let marked = v
                .get_help()
                .unwrap()
                .to_string()
                .ends_with(camcraft_core::job::UNTESTED);
            assert_eq!(marked, !a.spec().unwrap().reviewed(), "{}", v.get_name());
            (v.get_name().to_string(), marked)
        })
        .collect();
    assert_eq!(listed.len(), 10);
    let reviewed: Vec<&str> = listed
        .iter()
        .take_while(|(_, marked)| !*marked)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(reviewed, ["3d-spiral", "contour"]);
    assert!(
        listed
            .iter()
            .skip(reviewed.len())
            .all(|(_, marked)| *marked),
        "{listed:?}"
    );
    for (name, _) in &listed {
        let taken = <StrategyArg as ValueEnum>::from_str(name, false);
        assert!(taken.is_ok_and(|a| a.spec().is_ok()), "{name}");
    }
}
