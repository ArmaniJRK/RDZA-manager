use crate::config::{Config, Value};

use super::{BuildPlan, PlanError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlanReport {
    pub project_name: String,
    pub project_version: String,
    pub target: String,
    pub profile: String,
    pub artifact: String,
    pub plan: BuildPlan,
}

impl BuildPlanReport {
    pub fn from_config(config: &Config) -> Result<Self, PlanError> {
        let plan = BuildPlan::from_config(config)?;

        let project = config.section("project").unwrap();
        let build = config.section("build").unwrap();

        let project_name = match project.properties.get("name") {
            Some(Value::String(value)) => value.clone(),
            _ => unreachable!("validated project name"),
        };

        let project_version = match project.properties.get("version") {
            Some(Value::String(value)) => value.clone(),
            _ => unreachable!("validated project version"),
        };

        let target = match build.properties.get("target") {
            Some(Value::String(value)) => value.clone(),
            _ => unreachable!("validated build target"),
        };

        let profile = match build.properties.get("profile") {
            Some(Value::String(value)) => value.clone(),
            _ => unreachable!("validated build profile"),
        };

        let artifact = if target == "native" {
            "native".to_string()
        } else {
            let android = config.section("android").unwrap();

            match android.properties.get("target") {
                Some(Value::String(value)) => value.clone(),
                _ => return Err(PlanError::MissingAndroidArtifactTarget),
            }
        };

        Ok(Self {
            project_name,
            project_version,
            target,
            profile,
            artifact,
            plan,
        })
    }

    pub fn render(&self) -> Result<String, PlanError> {
        use std::fmt::Write;

        let order = self.plan.execution_order()?;
        let mut output = String::new();

        writeln!(output, "MŁOTEK — BUILD PLAN").unwrap();
        writeln!(output).unwrap();

        writeln!(output, "Projekt: {}", self.project_name).unwrap();
        writeln!(output, "Wersja: {}", self.project_version).unwrap();
        writeln!(output, "Cel: {}", self.target).unwrap();
        writeln!(output, "Profil: {}", self.profile).unwrap();
        writeln!(output, "Artefakt: {}", self.artifact).unwrap();

        writeln!(output).unwrap();
        writeln!(output, "ZADANIA:").unwrap();

        for (index, name) in order.iter().enumerate() {
            let task = self
                .plan
                .tasks
                .iter()
                .find(|task| task.name == *name)
                .unwrap();

            writeln!(output, "{}. {}", index + 1, task.name).unwrap();

            if task.dependencies.is_empty() {
                writeln!(output, "   Zależności: brak").unwrap();
            } else {
                writeln!(output, "   Zależności: {}", task.dependencies.join(", ")).unwrap();
            }
        }

        writeln!(output).unwrap();
        writeln!(output, "Liczba zadań: {}", order.len()).unwrap();
        writeln!(output, "Status: PLAN GOTOWY").unwrap();
        writeln!(output, "Wykonanie: NIE URUCHOMIONE").unwrap();

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_config(source: &str) -> Config {
        let tokens = crate::config::tokenize(source).unwrap();
        crate::config::parse(tokens).unwrap()
    }

    #[test]
    fn creates_native_build_report() {
        let config = parse_config(
            r#"
project {
    name = "Mlotek"
    version = "0.1.0"
    engine = "mlotek-core"
}
build {
    target = "native"
    profile = "debug"
}
"#,
        );

        let report = BuildPlanReport::from_config(&config).unwrap();

        assert_eq!(report.project_name, "Mlotek");
        assert_eq!(report.project_version, "0.1.0");
        assert_eq!(report.target, "native");
        assert_eq!(report.profile, "debug");
        assert_eq!(report.artifact, "native");
    }

    #[test]
    fn renders_tasks_and_dependencies() {
        let config = parse_config(
            r#"
project {
    name = "Mlotek"
    version = "0.1.0"
    engine = "mlotek-core"
}
build {
    target = "native"
    profile = "debug"
}
"#,
        );

        let report = BuildPlanReport::from_config(&config).unwrap();
        let output = report.render().unwrap();

        assert!(output.contains("MŁOTEK — BUILD PLAN"));
        assert!(output.contains("Projekt: Mlotek"));
        assert!(output.contains("Artefakt: native"));
        assert!(output.contains("Zależności: prepare"));
        assert!(output.contains("Status: PLAN GOTOWY"));
        assert!(output.contains("Wykonanie: NIE URUCHOMIONE"));
    }

    #[test]
    fn creates_android_apk_report() {
        let config = parse_config(
            r#"
project {
    name = "Mlotek"
    version = "0.1.0"
    engine = "mlotek-core"
}
build {
    target = "android"
    profile = "release"
}
android {
    enabled = true
    target = "apk"
    min_sdk = 23
}
"#,
        );

        let report = BuildPlanReport::from_config(&config).unwrap();

        assert_eq!(report.target, "android");
        assert_eq!(report.profile, "release");
        assert_eq!(report.artifact, "apk");
    }
}
