//! v0.1.2 rejects extra keys inside config, but accepts new top-level sections.
//! Only split settings on disk. The CLI and WebKit still see one Config.
use super::Config;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

const ACTIVITY_KEYS: [&str; 3] = ["resume_on_work", "parallel_limit", "long_run_minutes"];

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    config: Map<String, Value>,
    activity_settings: Map<String, Value>,
}

pub(super) fn serialize<S: Serializer>(config: &Config, writer: S) -> Result<S::Ok, S::Error> {
    use serde::ser::Error;
    let Value::Object(mut config) = serde_json::to_value(config).map_err(S::Error::custom)? else {
        return Err(S::Error::custom("expected a configuration object"));
    };
    let mut activity_settings = Map::new();
    for key in ACTIVITY_KEYS {
        if let Some(value) = config.remove(key) {
            activity_settings.insert(key.into(), value);
        }
    }
    Settings {
        config,
        activity_settings,
    }
    .serialize(writer)
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(reader: D) -> Result<Config, D::Error> {
    use serde::de::Error;
    // Development builds stored the three new preferences in config.
    let Settings {
        mut config,
        activity_settings,
    } = Settings::deserialize(reader)?;
    for (key, value) in activity_settings {
        if !ACTIVITY_KEYS.contains(&key.as_str()) || config.contains_key(&key) {
            return Err(D::Error::custom(format!(
                "invalid or duplicate activity setting: {key}"
            )));
        }
        config.insert(key, value);
    }
    serde_json::from_value(Value::Object(config)).map_err(D::Error::custom)
}
