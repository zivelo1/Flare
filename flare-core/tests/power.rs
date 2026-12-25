use flare_core::power::*;

/// Any fixed time: 1 January 2027.
const NOW: i64 = 1_798_761_600;

fn now() -> i64 {
    NOW
}

#[test]
fn test_defaults_to_balanced() {
    let pm = PowerManager::with_defaults();
    assert_eq!(pm.current_tier(), PowerTier::Balanced);
}

#[test]
fn test_data_activity_promotes_to_high() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_data_activity(t);
    pm.on_peer_discovered(t);
    pm.update_connected_peers(1);

    let rec = pm.evaluate(t + 1);
    assert_eq!(rec.tier, PowerTier::High);
}

#[test]
fn test_high_tier_auto_downgrades_after_timeout() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_data_activity(t);
    pm.on_peer_discovered(t);
    pm.update_connected_peers(1);

    // Enter High tier
    pm.evaluate(t + 1);

    // After high_duration_limit_secs + inactivity threshold, should downgrade
    let future = t
        + pm.config().high_duration_limit_secs as i64
        + pm.config().high_inactivity_threshold_secs as i64
        + 1;
    let rec = pm.evaluate(future);
    assert_eq!(rec.tier, PowerTier::Balanced); // Still peers, so Balanced
}

#[test]
fn test_no_peers_downgrades_to_low_power() {
    let pm = PowerManager::with_defaults();
    let t = now();

    // No peer activity at all — far in the past
    let rec = pm.evaluate(t);
    assert_eq!(rec.tier, PowerTier::LowPower);
}

#[test]
fn test_critical_battery_forces_ultra_low() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_data_activity(t);
    pm.on_peer_discovered(t);
    pm.update_connected_peers(5);
    pm.update_battery(10); // Critical

    let rec = pm.evaluate(t + 1);
    assert_eq!(rec.tier, PowerTier::UltraLow);
}

#[test]
fn test_low_battery_caps_at_balanced() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_data_activity(t);
    pm.on_peer_discovered(t);
    pm.update_connected_peers(1);
    pm.update_battery(25); // Low but not critical

    let rec = pm.evaluate(t + 1);
    // Would normally be High due to activity, but capped at Balanced
    assert_eq!(rec.tier, PowerTier::Balanced);
}

#[test]
fn test_user_battery_saver_forces_ultra_low() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_data_activity(t);
    pm.on_peer_discovered(t);
    pm.update_connected_peers(5);
    pm.update_battery(90);
    pm.set_user_battery_saver(true);

    let rec = pm.evaluate(t + 1);
    assert_eq!(rec.tier, PowerTier::UltraLow);
}

#[test]
fn test_pending_outbound_with_peers_promotes_high() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_peer_discovered(t);
    pm.update_connected_peers(1);
    pm.set_has_pending_outbound(true);

    let rec = pm.evaluate(t + 1);
    assert_eq!(rec.tier, PowerTier::High);
}

#[test]
fn test_burst_mode_in_low_power() {
    let pm = PowerManager::with_defaults();
    let t = now();
    let rec = pm.evaluate(t);
    assert_eq!(rec.tier, PowerTier::LowPower);
    assert!(rec.use_burst_mode);
    assert!(rec.burst_scan_duration_ms > 0);
    assert!(rec.burst_sleep_duration_ms > 0);
}

#[test]
fn test_no_burst_mode_in_high() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_data_activity(t);
    pm.on_peer_discovered(t);
    pm.update_connected_peers(1);
    let rec = pm.evaluate(t + 1);
    assert_eq!(rec.tier, PowerTier::High);
    assert!(!rec.use_burst_mode);
}

#[test]
fn test_tier_params_get() {
    let params = TierParams {
        high: 100u32,
        balanced: 200,
        low_power: 300,
        ultra_low: 400,
    };
    assert_eq!(params.get(PowerTier::High), 100);
    assert_eq!(params.get(PowerTier::Balanced), 200);
    assert_eq!(params.get(PowerTier::LowPower), 300);
    assert_eq!(params.get(PowerTier::UltraLow), 400);
}

#[test]
fn test_peers_recently_seen_stays_balanced() {
    let pm = PowerManager::with_defaults();
    let t = now();
    pm.on_peer_discovered(t);

    // 30 seconds later, peer no longer connected but was recently seen
    let rec = pm.evaluate(t + 30);
    assert_eq!(rec.tier, PowerTier::Balanced);
}
