//! Sets the field that only Linux has, with no `cfg` of its own.

use linux_only_field::Config;

#[test]
fn should_hold_the_field_when_it_is_set() {
    // given
    let config = Config {
        on_linux: true,
        ..Config::default()
    };

    // when
    let set = config.on_linux;

    // then
    assert!(set);
}
