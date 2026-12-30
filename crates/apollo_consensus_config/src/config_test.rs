use std::time::Duration;

use validator::Validate;

use super::{ConsensusDynamicConfig, Timeout, TimeoutsConfig};

#[test]
fn far_behind_proposal_threshold_default_is_valid() {
    let config = ConsensusDynamicConfig::default();
    assert_eq!(config.far_behind_proposal_threshold, 30);
    assert!(config.validate().is_ok());
}

#[test]
fn far_behind_proposal_threshold_must_be_in_range_5_to_1000() {
    // Must be at least 5 and at most 1000 (inclusive bounds).
    for valid in [5, 30, 1000] {
        let config =
            ConsensusDynamicConfig { far_behind_proposal_threshold: valid, ..Default::default() };
        assert!(config.validate().is_ok(), "{valid} should be accepted");
    }
    for invalid in [4, 1001] {
        let config =
            ConsensusDynamicConfig { far_behind_proposal_threshold: invalid, ..Default::default() };
        assert!(config.validate().is_err(), "{invalid} should be rejected");
    }
}

#[test]
fn proposal_init_timeout_grows_with_round_up_to_the_proposal_timeout() {
    let constant =
        |secs| Timeout::new(Duration::from_secs(secs), Duration::ZERO, Duration::from_secs(secs));
    let proposal_init =
        Timeout::new(Duration::from_secs(3), Duration::from_secs(1), Duration::from_secs(15));
    let mut timeouts = TimeoutsConfig::new(constant(5), proposal_init, constant(1), constant(1));

    for (round, expected_secs) in [(0, 3), (1, 4), (2, 5), (3, 5)] {
        assert_eq!(timeouts.get_proposal_init_timeout(round), Duration::from_secs(expected_secs));
    }

    timeouts.scale_by(2.0);
    assert_eq!(timeouts.get_proposal_init_timeout(0), Duration::from_secs(6));
}
