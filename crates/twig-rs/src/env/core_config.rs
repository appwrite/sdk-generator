//! Settings of `CoreExtension` (date/number defaults) and host hooks for time, randomness and timezones.

use super::Environment;
#[cfg(feature = "date")]
use crate::ext::core::date::{ActiveTimezoneGuard, TimezoneDatabase};
use crate::sync::MaybeSendSync;
use std::sync::Arc;

/// The current time as `(seconds, microseconds)` since the epoch.
#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
pub type Clock = Arc<dyn Fn() -> (i64, i64) + Send + Sync>;
/// The current time as `(seconds, microseconds)` since the epoch.
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub type Clock = Arc<dyn Fn() -> (i64, i64)>;

/// A stream of random 32-bit words (what PHP's `mt_rand()` draws from).
#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
pub type Rng = Arc<dyn Fn() -> u32 + Send + Sync>;
/// A stream of random 32-bit words (what PHP's `mt_rand()` draws from).
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub type Rng = Arc<dyn Fn() -> u32>;

/// `CoreExtension`'s configurable state, host hooks and resource limits.
#[derive(Clone)]
pub struct CoreConfig {
    /// Default format of the `date` filter (`setDateFormat()`).
    pub date_format: String,
    /// Default format of the `date` filter for intervals.
    pub interval_format: String,
    /// The Twig-level default timezone (`setTimezone()`); `None` falls back to `default_timezone`.
    pub timezone: Option<String>,
    /// What PHP's `date_default_timezone_get()` returns.
    pub default_timezone: String,
    /// Defaults of `number_format`: decimals, decimal point, thousands separator.
    pub number_format: (i64, String, String),
    /// The time source used by `date("now")` and relative dates.
    pub clock: Clock,
    /// The random source of `random` and `shuffle`.
    pub rng: Rng,
    /// The environment-owned timezone provider and its parsed-zone cache.
    #[cfg(feature = "date")]
    pub(crate) timezone_database: Option<Arc<TimezoneDatabase>>,
    /// What `render_bytes()` writes for characters the output charset lacks.
    pub unmappable: crate::charset::Unmappable,
    /// Enums the host registered for `enum()` and `enum_cases()`, by class name.
    pub enums: std::collections::HashMap<String, Arc<crate::ext::core::EnumDef>>,
    /// Resource limits applied while rendering.
    pub limits: super::Limits,
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            date_format: "F j, Y H:i".to_owned(),
            interval_format: "%d days".to_owned(),
            timezone: None,
            default_timezone: "UTC".to_owned(),
            number_format: (0, ".".to_owned(), ",".to_owned()),
            clock: crate::ext::core::system_clock(),
            rng: crate::ext::core::system_rng(),
            #[cfg(feature = "date")]
            timezone_database: None,
            unmappable: crate::charset::Unmappable::default(),
            enums: std::collections::HashMap::new(),
            limits: super::Limits::default(),
        }
    }
}

impl Environment {
    /// `CoreExtension::setDateFormat()`: `None` leaves a format unchanged.
    pub fn set_date_format(&mut self, format: Option<&str>, interval_format: Option<&str>) {
        if let Some(f) = format {
            self.core.date_format = f.to_owned();
        }
        if let Some(f) = interval_format {
            self.core.interval_format = f.to_owned();
        }
    }

    /// `CoreExtension::setTimezone()`; the name is validated by the `date` feature.
    pub fn set_timezone(&mut self, timezone: &str) -> Result<(), String> {
        #[cfg(feature = "date")]
        let _timezone_scope = ActiveTimezoneGuard::enter(self.core.timezone_database.as_ref());
        crate::ext::core::validate_timezone(timezone)?;
        self.core.timezone = Some(timezone.to_owned());
        Ok(())
    }

    /// PHP's `date_default_timezone_set()`: the zone used for strings without one and when no
    /// Twig-level timezone is configured.
    pub fn set_default_timezone(&mut self, timezone: &str) -> Result<(), String> {
        #[cfg(feature = "date")]
        let _timezone_scope = ActiveTimezoneGuard::enter(self.core.timezone_database.as_ref());
        crate::ext::core::validate_timezone(timezone)?;
        self.core.default_timezone = timezone.to_owned();
        Ok(())
    }

    /// Replaces this environment's timezone database and clears its parsed-zone cache.
    #[cfg(feature = "date")]
    pub fn set_tz_provider(
        &mut self,
        provider: impl Fn(&str) -> Option<Vec<u8>> + MaybeSendSync + 'static,
    ) {
        self.core.timezone_database = Some(Arc::new(TimezoneDatabase::new(Box::new(provider))));
    }

    /// Removes this environment's timezone database, restoring the thread default and system lookup.
    #[cfg(feature = "date")]
    pub fn remove_tz_provider(&mut self) {
        self.core.timezone_database = None;
    }

    /// `CoreExtension::setNumberFormat()`.
    pub fn set_number_format(&mut self, decimals: i64, point: &str, thousands: &str) {
        self.core.number_format = (decimals, point.to_owned(), thousands.to_owned());
    }

    /// Replaces the clock behind `date()` without arguments, `now` and relative formats.
    pub fn set_clock(&mut self, clock: impl Fn() -> (i64, i64) + MaybeSendSync + 'static) {
        self.core.clock = Arc::new(clock);
    }

    /// The policy for characters the output charset cannot represent (`render_bytes()`).
    pub fn set_unmappable(&mut self, policy: crate::charset::Unmappable) {
        self.core.unmappable = policy;
    }

    /// Replaces the random source behind `random` and `shuffle`.
    pub fn set_rng(&mut self, rng: impl Fn() -> u32 + MaybeSendSync + 'static) {
        self.core.rng = Arc::new(rng);
    }

    /// Like PHP's `mt_srand($seed)`: a deterministic Mersenne Twister stream.
    pub fn seed_random(&mut self, seed: u32) {
        self.core.rng = crate::ext::core::seeded_rng(seed);
    }

    /// Registers a PHP enum for `enum()` and `enum_cases()`: `cases` are `(name, value)` in
    /// declaration order, with `None` as the value of unit cases.
    pub fn register_enum(&mut self, class: &str, cases: Vec<(String, Option<crate::Value>)>) {
        let def = crate::ext::core::EnumDef::new(class, cases);
        self.core
            .enums
            .insert(def.class().to_owned(), Arc::new(def));
    }

    /// Replaces the resource limits (see [`Limits`](super::Limits)).
    pub fn set_limits(&mut self, limits: super::Limits) {
        self.core.limits = limits;
    }

    /// The configured resource limits.
    pub fn limits(&self) -> super::Limits {
        self.core.limits
    }

    /// The core extension settings (date/number defaults, host hooks, unmappable policy and limits).
    pub fn core_config(&self) -> &CoreConfig {
        &self.core
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "date")]
    use crate::env::{Extension, Function};
    #[cfg(feature = "date")]
    use crate::ext::core::date::Zone;
    #[cfg(feature = "date")]
    use crate::loader::ArrayLoader;
    #[cfg(feature = "date")]
    use crate::runtime::{Natives, Params};
    #[cfg(feature = "date")]
    use crate::value::{Array, Value};
    #[cfg(feature = "date")]
    use std::sync::Arc;

    #[test]
    fn defaults_and_setters() {
        let mut env = Environment::new();
        assert_eq!(env.core_config().date_format, "F j, Y H:i");
        env.set_date_format(Some("Y"), None);
        env.set_date_format(None, Some("%h"));
        assert_eq!(
            (
                env.core_config().date_format.as_str(),
                env.core_config().interval_format.as_str()
            ),
            ("Y", "%h")
        );
        env.set_number_format(2, ",", ".");
        assert_eq!(
            env.number_format_defaults(),
            (2, ",".to_owned(), ".".to_owned())
        );
        env.set_clock(|| (5, 6));
        assert_eq!((env.core_config().clock)(), (5, 6));
        env.register_enum("\\App\\E", vec![("A".to_owned(), None)]);
        assert!(env.core_config().enums.contains_key("App\\E"));
        env.set_rng(|| 7);
        assert_eq!((env.core_config().rng)(), 7);
    }

    #[cfg(feature = "date")]
    fn fixed_tzif(offset: i32, abbreviation: &[u8]) -> Vec<u8> {
        let mut bytes = b"TZif\0".to_vec();
        bytes.extend([0; 15]);
        for count in [0u32, 0, 0, 0, 1, (abbreviation.len() + 1) as u32] {
            bytes.extend(count.to_be_bytes());
        }
        bytes.extend(offset.to_be_bytes());
        bytes.extend([0, 0]);
        bytes.extend(abbreviation);
        bytes.push(0);
        bytes
    }

    #[cfg(feature = "date")]
    fn zone_template(zone: &str) -> String {
        format!("{{{{ 0|date('H:i P', '{zone}') }}}}")
    }

    #[cfg(feature = "date")]
    fn test_environment(zone: &str, offset: i32, template: String) -> Environment {
        let mut env = Environment::new();
        let zone_name = zone.to_owned();
        let bytes = fixed_tzif(offset, b"TST");
        env.set_tz_provider(move |name| (name == zone_name).then(|| bytes.clone()));
        env.set_default_timezone(zone)
            .expect("provider validates zone");
        env.set_timezone(zone).expect("provider validates zone");
        env.set_loader(ArrayLoader::with_templates([("inner", template)]));
        env
    }

    #[cfg(feature = "date")]
    struct NestedRenderExtension {
        with_provider: Arc<Environment>,
        without_provider: Arc<Environment>,
        zone: String,
    }

    #[cfg(feature = "date")]
    impl Extension for NestedRenderExtension {
        fn name(&self) -> &str {
            "twig-test-nested-timezone-render"
        }

        fn functions(&self) -> Vec<Function> {
            vec![Function::new("nested_timezone_render")]
        }

        fn register_natives(&self, natives: &mut Natives) {
            let with_provider = self.with_provider.clone();
            let without_provider = self.without_provider.clone();
            let zone = self.zone.clone();
            natives.function("nested_timezone_render", Params::default(), move |_, _| {
                let nested = with_provider.render("inner", Array::new())?;
                let masked = without_provider.render("inner", Array::new()).is_err();
                let restored = Zone::parse(&zone)
                    .map(|zone| zone.info_at(0).offset)
                    .map_err(crate::Error::runtime)?;
                Ok(Value::str(format!("{nested}|{masked}|{restored}")))
            });
        }
    }

    #[cfg(feature = "date")]
    #[test]
    fn environments_keep_distinct_timezone_data_and_validate_with_their_provider() {
        crate::ext::core::date::set_tz_provider(None);
        let zone = format!("TwigTest/EnvIsolation-{}", std::process::id());
        let first = test_environment(&zone, 3600, zone_template(&zone));
        let second = test_environment(&zone, 7200, zone_template(&zone));
        let mut without_provider = Environment::new();
        without_provider.set_loader(ArrayLoader::with_templates([(
            "inner",
            zone_template(&zone),
        )]));

        assert_eq!(
            first.render("inner", Array::new()).as_deref(),
            Ok("01:00 +01:00")
        );
        assert_eq!(
            second.render("inner", Array::new()).as_deref(),
            Ok("02:00 +02:00")
        );
        assert!(without_provider.render("inner", Array::new()).is_err());
    }

    #[cfg(feature = "date")]
    #[test]
    fn nested_renders_switch_and_restore_the_active_timezone_database() {
        crate::ext::core::date::set_tz_provider(None);
        let zone = format!("TwigTest/NestedScope-{}", std::process::id());
        let with_provider = Arc::new(test_environment(&zone, 7200, zone_template(&zone)));
        let mut without_provider = Environment::new();
        without_provider.set_loader(ArrayLoader::with_templates([(
            "inner",
            zone_template(&zone),
        )]));
        let mut outer = test_environment(&zone, 3600, String::new());
        outer
            .add_extension(NestedRenderExtension {
                with_provider,
                without_provider: Arc::new(without_provider),
                zone: zone.clone(),
            })
            .expect("test extension registers");
        outer.set_loader(ArrayLoader::with_templates([(
            "outer",
            format!("{{{{ nested_timezone_render() }}}}|{{{{ 0|date('P', '{zone}') }}}}"),
        )]));

        assert_eq!(
            outer.render("outer", Array::new()).as_deref(),
            Ok("02:00 +02:00|true|3600|+01:00")
        );
    }

    #[cfg(feature = "date")]
    #[test]
    fn thread_default_provider_remains_available_outside_and_without_environment_provider() {
        crate::ext::core::date::set_tz_provider(None);
        let zone = format!("TwigTest/ThreadDefault-{}", std::process::id());
        let bytes = fixed_tzif(10_800, b"DEF");
        let provider_zone = zone.clone();
        crate::ext::core::date::set_tz_provider(Some(Box::new(move |name| {
            (name == provider_zone).then(|| bytes.clone())
        })));
        let info = Zone::parse(&zone).map(|zone| zone.info_at(0));
        assert_eq!(info.map(|info| info.offset), Ok(10_800));

        let mut env = Environment::new();
        env.set_default_timezone(&zone)
            .expect("thread default validates zone");
        env.set_loader(ArrayLoader::with_templates([(
            "inner",
            "{{ 0|date('P') }}",
        )]));
        assert_eq!(env.render("inner", Array::new()).as_deref(), Ok("+03:00"));
        let env_zone = zone.clone();
        let env_bytes = fixed_tzif(7200, b"ENV");
        env.set_tz_provider(move |name| (name == env_zone).then(|| env_bytes.clone()));
        assert_eq!(env.render("inner", Array::new()).as_deref(), Ok("+02:00"));
        env.remove_tz_provider();
        assert_eq!(env.render("inner", Array::new()).as_deref(), Ok("+03:00"));
        crate::ext::core::date::set_tz_provider(None);
    }

    #[cfg(feature = "date")]
    #[test]
    fn environment_provider_cache_survives_renders_and_is_replaced_with_the_provider() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        crate::ext::core::date::set_tz_provider(None);
        let zone = format!("TwigTest/ProviderCache-{}", std::process::id());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut env = Environment::new();
        let provider_calls = calls.clone();
        let provider_zone = zone.clone();
        let first_bytes = fixed_tzif(3600, b"ONE");
        env.set_tz_provider(move |name| {
            if name == provider_zone {
                provider_calls.fetch_add(1, Ordering::Relaxed);
                Some(first_bytes.clone())
            } else {
                None
            }
        });
        env.set_loader(ArrayLoader::with_templates([(
            "inner",
            zone_template(&zone),
        )]));

        assert_eq!(
            env.render("inner", Array::new()).as_deref(),
            Ok("01:00 +01:00")
        );
        assert_eq!(
            env.render("inner", Array::new()).as_deref(),
            Ok("01:00 +01:00")
        );
        assert_eq!(calls.load(Ordering::Relaxed), 1);

        let replacement_calls = Arc::new(AtomicUsize::new(0));
        let provider_calls = replacement_calls.clone();
        let provider_zone = zone.clone();
        let replacement_bytes = fixed_tzif(-7200, b"TWO");
        env.set_tz_provider(move |name| {
            if name == provider_zone {
                provider_calls.fetch_add(1, Ordering::Relaxed);
                Some(replacement_bytes.clone())
            } else {
                None
            }
        });
        assert_eq!(
            env.render("inner", Array::new()).as_deref(),
            Ok("22:00 -02:00")
        );
        assert_eq!(replacement_calls.load(Ordering::Relaxed), 1);
    }
}
