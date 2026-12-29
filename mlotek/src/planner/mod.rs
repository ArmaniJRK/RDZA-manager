pub mod report;
pub use report::BuildPlanReport;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::config::{validate, Config, ValidationError, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    EmptyTaskName,
    DuplicateTask(String),
    UnknownDependency { task: String, dependency: String },
    DependencyCycle(Vec<String>),
    InvalidConfiguration(Vec<ValidationError>),
    MissingAndroidArtifactTarget,
}

impl BuildPlan {
    pub fn from_config(config: &Config) -> Result<Self, PlanError> {
        validate(config).map_err(PlanError::InvalidConfiguration)?;

        let build = config.section("build").expect("validated build section");

        let target = match build.properties.get("target") {
            Some(Value::String(value)) => value.as_str(),
            _ => unreachable!("validated build target"),
        };

        let profile = match build.properties.get("profile") {
            Some(Value::String(value)) => value.as_str(),
            _ => unreachable!("validated build profile"),
        };

        let mut tasks = vec![
            Task {
                name: "prepare".into(),
                dependencies: vec![],
            },
            Task {
                name: "resolve-dependencies".into(),
                dependencies: vec!["prepare".into()],
            },
            Task {
                name: format!("configure-profile-{}", profile),
                dependencies: vec!["resolve-dependencies".into()],
            },
        ];

        let profile_task = format!("configure-profile-{}", profile);

        match target {
            "native" => {
                tasks.extend([
                    Task {
                        name: "compile-native".into(),
                        dependencies: vec![profile_task],
                    },
                    Task {
                        name: "run-tests".into(),
                        dependencies: vec!["compile-native".into()],
                    },
                    Task {
                        name: "package-native".into(),
                        dependencies: vec!["run-tests".into()],
                    },
                ]);
            }
            "android" => {
                let android = config
                    .section("android")
                    .expect("validated Android section");

                let artifact = match android.properties.get("target") {
                    Some(Value::String(value)) if value == "apk" || value == "aab" => {
                        value.as_str()
                    }
                    _ => return Err(PlanError::MissingAndroidArtifactTarget),
                };

                tasks.extend([
                    Task {
                        name: "configure-android".into(),
                        dependencies: vec![profile_task],
                    },
                    Task {
                        name: "compile-android".into(),
                        dependencies: vec!["configure-android".into()],
                    },
                    Task {
                        name: "run-tests".into(),
                        dependencies: vec!["compile-android".into()],
                    },
                    Task {
                        name: format!("package-{}", artifact),
                        dependencies: vec!["run-tests".into()],
                    },
                ]);
            }
            _ => unreachable!("validated build target"),
        }

        let plan = Self { tasks };
        plan.validate()?;
        Ok(plan)
    }

    pub fn validate(&self) -> Result<(), PlanError> {
        let mut names = HashSet::new();

        for task in &self.tasks {
            if task.name.trim().is_empty() {
                return Err(PlanError::EmptyTaskName);
            }

            if !names.insert(task.name.as_str()) {
                return Err(PlanError::DuplicateTask(task.name.clone()));
            }
        }

        for task in &self.tasks {
            for dependency in &task.dependencies {
                if !names.contains(dependency.as_str()) {
                    return Err(PlanError::UnknownDependency {
                        task: task.name.clone(),
                        dependency: dependency.clone(),
                    });
                }
            }
        }

        Ok(())
    }

    pub fn execution_order(&self) -> Result<Vec<String>, PlanError> {
        self.validate()?;

        let count = self.tasks.len();
        let mut indexes = HashMap::new();

        for (index, task) in self.tasks.iter().enumerate() {
            indexes.insert(task.name.as_str(), index);
        }

        let mut indegree = vec![0usize; count];
        let mut dependents = vec![Vec::<usize>::new(); count];

        for (task_index, task) in self.tasks.iter().enumerate() {
            indegree[task_index] = task.dependencies.len();

            for dependency in &task.dependencies {
                let dependency_index = indexes[dependency.as_str()];
                dependents[dependency_index].push(task_index);
            }
        }

        let mut ready = VecDeque::new();

        for (index, degree) in indegree.iter().enumerate() {
            if *degree == 0 {
                ready.push_back(index);
            }
        }

        let mut order = Vec::with_capacity(count);

        while let Some(index) = ready.pop_front() {
            order.push(self.tasks[index].name.clone());

            for &dependent in &dependents[index] {
                indegree[dependent] -= 1;

                if indegree[dependent] == 0 {
                    ready.push_back(dependent);
                }
            }
        }

        if order.len() != count {
            let cycle = indegree
                .iter()
                .enumerate()
                .filter(|(_, degree)| **degree > 0)
                .map(|(index, _)| self.tasks[index].name.clone())
                .collect();

            return Err(PlanError::DependencyCycle(cycle));
        }

        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_plan() {
        let plan = BuildPlan {
            tasks: vec![
                Task {
                    name: "compile".into(),
                    dependencies: vec![],
                },
                Task {
                    name: "package".into(),
                    dependencies: vec!["compile".into()],
                },
            ],
        };

        assert_eq!(plan.validate(), Ok(()));
    }

    #[test]
    fn rejects_duplicate_tasks() {
        let plan = BuildPlan {
            tasks: vec![
                Task {
                    name: "build".into(),
                    dependencies: vec![],
                },
                Task {
                    name: "build".into(),
                    dependencies: vec![],
                },
            ],
        };

        assert_eq!(
            plan.validate(),
            Err(PlanError::DuplicateTask("build".into()))
        );
    }

    #[test]
    fn rejects_unknown_dependencies() {
        let plan = BuildPlan {
            tasks: vec![Task {
                name: "package".into(),
                dependencies: vec!["missing".into()],
            }],
        };

        assert_eq!(
            plan.validate(),
            Err(PlanError::UnknownDependency {
                task: "package".into(),
                dependency: "missing".into(),
            })
        );
    }

    #[test]
    fn rejects_empty_task_names() {
        let plan = BuildPlan {
            tasks: vec![Task {
                name: " ".into(),
                dependencies: vec![],
            }],
        };

        assert_eq!(plan.validate(), Err(PlanError::EmptyTaskName));
    }

    #[test]
    fn calculates_dependency_order() {
        let plan = BuildPlan {
            tasks: vec![
                Task {
                    name: "package".into(),
                    dependencies: vec!["compile".into()],
                },
                Task {
                    name: "compile".into(),
                    dependencies: vec!["configure".into()],
                },
                Task {
                    name: "configure".into(),
                    dependencies: vec![],
                },
            ],
        };

        assert_eq!(
            plan.execution_order().unwrap(),
            vec!["configure", "compile", "package"]
        );
    }

    #[test]
    fn detects_dependency_cycles() {
        let plan = BuildPlan {
            tasks: vec![
                Task {
                    name: "compile".into(),
                    dependencies: vec!["package".into()],
                },
                Task {
                    name: "package".into(),
                    dependencies: vec!["compile".into()],
                },
            ],
        };

        assert_eq!(
            plan.execution_order(),
            Err(PlanError::DependencyCycle(vec![
                "compile".into(),
                "package".into(),
            ]))
        );
    }

    #[test]
    fn handles_independent_tasks() {
        let plan = BuildPlan {
            tasks: vec![
                Task {
                    name: "compile".into(),
                    dependencies: vec![],
                },
                Task {
                    name: "test".into(),
                    dependencies: vec![],
                },
            ],
        };

        assert_eq!(plan.execution_order().unwrap(), vec!["compile", "test"]);
    }

    fn parse_config(source: &str) -> crate::config::Config {
        let tokens = crate::config::tokenize(source).unwrap();
        crate::config::parse(tokens).unwrap()
    }

    #[test]
    fn generates_native_build_plan() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}"
        );

        let plan = BuildPlan::from_config(&config).unwrap();

        assert_eq!(
            plan.execution_order().unwrap(),
            vec![
                "prepare",
                "resolve-dependencies",
                "configure-profile-debug",
                "compile-native",
                "run-tests",
                "package-native",
            ]
        );
    }

    #[test]
    fn generates_android_apk_plan() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"android\"\n profile = \"debug\"\n}\nandroid {\n enabled = true\n target = \"apk\"\n min_sdk = 23\n}"
        );

        let plan = BuildPlan::from_config(&config).unwrap();
        let order = plan.execution_order().unwrap();

        assert!(order.contains(&"compile-android".to_string()));
        assert!(order.contains(&"package-apk".to_string()));
        assert!(!order.contains(&"package-aab".to_string()));
    }

    #[test]
    fn generates_android_aab_plan() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"android\"\n profile = \"release\"\n}\nandroid {\n enabled = true\n target = \"aab\"\n min_sdk = 23\n}"
        );

        let plan = BuildPlan::from_config(&config).unwrap();
        let order = plan.execution_order().unwrap();

        assert!(order.contains(&"package-aab".to_string()));
        assert!(order.contains(&"configure-profile-release".to_string()));
    }

    #[test]
    fn uses_selected_build_profile() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"release\"\n}"
        );

        let plan = BuildPlan::from_config(&config).unwrap();
        let order = plan.execution_order().unwrap();

        assert!(order.contains(&"configure-profile-release".to_string()));
        assert!(!order.contains(&"configure-profile-debug".to_string()));
    }

    #[test]
    fn rejects_invalid_configuration() {
        let config = crate::config::Config::new();

        assert!(matches!(
            BuildPlan::from_config(&config),
            Err(PlanError::InvalidConfiguration(_))
        ));
    }
}
