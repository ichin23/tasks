use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureModules {
    #[serde(default = "default_true")]
    pub agent: bool,
    #[serde(default = "default_true")]
    pub projects: bool,
    #[serde(default = "default_true")]
    pub habits: bool,
    #[serde(default = "default_true")]
    pub courses: bool,
    #[serde(default = "default_true")]
    pub workouts: bool,
    #[serde(default = "default_true")]
    pub lists: bool,
    #[serde(default = "default_true")]
    pub hydration: bool,
}

impl Default for FeatureModules {
    fn default() -> Self {
        Self {
            agent: true,
            projects: true,
            habits: true,
            courses: true,
            workouts: true,
            lists: true,
            hydration: true,
        }
    }
}

impl FeatureModules {
    pub fn disabled_labels_pt(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if !self.projects {
            out.push("Projetos & Tarefas");
        }
        if !self.habits {
            out.push("Hábitos");
        }
        if !self.courses {
            out.push("Aulas e Faltas");
        }
        if !self.workouts {
            out.push("Academia");
        }
        if !self.lists {
            out.push("Listas");
        }
        if !self.hydration {
            out.push("Hidratação");
        }
        if !self.agent {
            out.push("Agente IA");
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_true")]
    pub auto_reschedule_enabled: bool,
    #[serde(default)]
    pub modules: FeatureModules,
    pub updated_at: DateTime<Utc>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_reschedule_enabled: true,
            modules: FeatureModules::default(),
            updated_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateFeatureModules {
    pub agent: Option<bool>,
    pub projects: Option<bool>,
    pub habits: Option<bool>,
    pub courses: Option<bool>,
    pub workouts: Option<bool>,
    pub lists: Option<bool>,
    pub hydration: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateAppSettingsRequest {
    pub auto_reschedule_enabled: Option<bool>,
    pub modules: Option<UpdateFeatureModules>,
}

impl AppSettings {
    pub fn apply_update(&mut self, req: &UpdateAppSettingsRequest, now: DateTime<Utc>) {
        if let Some(auto) = req.auto_reschedule_enabled {
            self.auto_reschedule_enabled = auto;
        }
        if let Some(ref m) = req.modules {
            if let Some(v) = m.agent {
                self.modules.agent = v;
            }
            if let Some(v) = m.projects {
                self.modules.projects = v;
            }
            if let Some(v) = m.habits {
                self.modules.habits = v;
            }
            if let Some(v) = m.courses {
                self.modules.courses = v;
            }
            if let Some(v) = m.workouts {
                self.modules.workouts = v;
            }
            if let Some(v) = m.lists {
                self.modules.lists = v;
            }
            if let Some(v) = m.hydration {
                self.modules.hydration = v;
            }
        }
        self.updated_at = now;
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use crate::api::SseEvent;
    use crate::settings::{
        AppSettings, FeatureModules, UpdateAppSettingsRequest, UpdateFeatureModules,
    };

    #[test]
    fn default_app_settings_has_everything_enabled() {
        let s = AppSettings::default();
        assert!(s.auto_reschedule_enabled);
        assert!(s.modules.agent);
        assert!(s.modules.projects);
        assert!(s.modules.habits);
        assert!(s.modules.courses);
        assert!(s.modules.workouts);
        assert!(s.modules.lists);
        assert!(s.modules.hydration);
    }

    #[test]
    fn partial_patch_preserves_untouched_fields() {
        let mut s = AppSettings::default();
        let now = Utc::now();

        s.apply_update(
            &UpdateAppSettingsRequest {
                auto_reschedule_enabled: None,
                modules: Some(UpdateFeatureModules {
                    hydration: Some(false),
                    courses: Some(false),
                    ..Default::default()
                }),
            },
            now,
        );

        assert!(s.auto_reschedule_enabled);
        assert!(!s.modules.hydration);
        assert!(!s.modules.courses);
        assert!(s.modules.agent);
        assert!(s.modules.projects);
        assert!(s.modules.habits);
        assert!(s.modules.workouts);
        assert!(s.modules.lists);
        assert_eq!(s.updated_at, now);

        s.apply_update(
            &UpdateAppSettingsRequest {
                auto_reschedule_enabled: Some(false),
                modules: None,
            },
            now,
        );
        assert!(!s.auto_reschedule_enabled);
        assert!(!s.modules.hydration);
        assert!(!s.modules.courses);
        assert!(s.modules.projects);
    }

    #[test]
    fn serde_roundtrip_and_missing_fields_default_true() {
        let empty: FeatureModules = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, FeatureModules::default());

        let settings = AppSettings::default();
        let ev = SseEvent::SettingsUpdated {
            settings: settings.clone(),
        };
        let encoded = serde_json::to_string(&ev).unwrap();
        assert!(encoded.contains("\"event\":\"settings_updated\""));
        let decoded: SseEvent = serde_json::from_str(&encoded).unwrap();
        match decoded {
            SseEvent::SettingsUpdated { settings: d } => assert_eq!(d, settings),
            other => panic!("unexpected sse event: {other:?}"),
        }
    }

    #[test]
    fn disabled_labels_pt_lists_only_off_modules() {
        let mut m = FeatureModules::default();
        assert!(m.disabled_labels_pt().is_empty());
        m.courses = false;
        m.hydration = false;
        assert_eq!(m.disabled_labels_pt(), vec!["Aulas e Faltas", "Hidratação"]);
    }
}
