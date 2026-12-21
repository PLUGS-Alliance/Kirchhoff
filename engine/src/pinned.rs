//! The Specification port's adapter today: spec/'s core (`spec_core::Spec`), which `spec_pinned` loads from PLUGS's
//! files at the pinned commit and `requirements/limits/CLASS.json`, with the pin that names those files.

use crate::ports::{refused, Refused, Specification};
use json::Json;
use spec_core::Spec;

pub struct Pinned {
    pub spec: Spec,
    /// `requirements/specification.json`, as read through the Store.
    pub pin: Json,
}

impl spec_core::Specification for Pinned {
    fn limit(&self, key: &str, profile: Option<&str>) -> Result<f64, Refused> {
        self.spec.limit(key, profile)
    }

    fn rules(&self, profile: Option<&str>) -> Result<Vec<(String, Json)>, Refused> {
        self.spec.rules(profile)
    }

    fn row(&self, key: &str) -> Option<&Json> {
        self.spec.row(key)
    }

    fn profiles(&self) -> &[String] {
        &self.spec.order
    }
}

impl Specification for Pinned {
    fn line(&self) -> String {
        self.spec.line()
    }

    fn checked(&self) -> String {
        self.spec.checked.clone()
    }

    fn limits_name(&self) -> String {
        self.spec.limits_name()
    }

    fn class(&self) -> String {
        self.spec.class.clone()
    }

    fn default_profile(&self) -> String {
        self.spec.default.clone()
    }

    fn profile_name(&self, name: Option<&str>) -> Result<String, Refused> {
        let (name, _) = self.spec.profile(name)?;
        Ok(name)
    }

    fn profile_said(&self, name: &str) -> Result<Json, Refused> {
        let (_, said) = self.spec.profile(Some(name))?;
        Ok(said)
    }

    fn bench_figures(&self) -> Vec<(String, Json)> {
        match self.spec.limits().get("bench") {
            Some(Json::Object(fields)) => fields.clone(),
            _ => Vec::new(),
        }
    }

    fn table(&self, key: &str) -> Result<Json, Refused> {
        let table = self.spec.table(key)?;
        match table.get("values") {
            Some(values) => Ok(values.clone()),
            None => refused(format!("the table {} has no values", key)),
        }
    }

    fn compose(&self, design: &Json, profile: Option<&str>) -> Result<Json, Refused> {
        self.spec.compose(design, profile)
    }

    fn pinned_files(&self) -> Vec<(String, String)> {
        match spec_core::pinned(&self.pin) {
            Ok(files) => files,
            Err(_) => Vec::new(),
        }
    }
}

/// Checks that the limits file the specification was loaded from is the one the Store read, by its hash.
pub fn same_limits(spec: &Pinned, read_sha256: &str) -> Result<(), Refused> {
    let name = spec.spec.limits_name();
    let Some(at) = name.rfind('@') else {
        return refused(format!("the limits are named {} with no hash", name));
    };
    if read_sha256.starts_with(&name[at + 1..]) {
        Ok(())
    } else {
        refused(format!("the limits file changed while it was read: {} and {}", name, read_sha256))
    }
}
