use std::collections::HashMap;

use crate::planner::{BuildPlan, PlanError, Task};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStatus {
    Success,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskResult {
    pub task: String,
    pub status: TaskStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionReport {
    pub results: Vec<TaskResult>,
}

impl ExecutionReport {
    pub fn is_success(&self) -> bool {
        self.results
            .iter()
            .all(|result| result.status == TaskStatus::Success)
    }

    pub fn count(&self, status: TaskStatus) -> usize {
        self.results
            .iter()
            .filter(|result| result.status == status)
            .count()
    }
}

pub struct Executor;

impl Executor {
    pub fn execute<F>(plan: &BuildPlan, mut runner: F) -> Result<ExecutionReport, PlanError>
    where
        F: FnMut(&Task) -> Result<(), String>,
    {
        let order = plan.execution_order()?;
        let tasks: HashMap<&str, &Task> = plan
            .tasks
            .iter()
            .map(|task| (task.name.as_str(), task))
            .collect();

        let mut statuses: HashMap<String, TaskStatus> = HashMap::new();
        let mut results = Vec::with_capacity(order.len());

        for name in order {
            let task = tasks[name.as_str()];

            let blocked_by: Vec<String> = task
                .dependencies
                .iter()
                .filter(|dependency| {
                    statuses.get(dependency.as_str()) != Some(&TaskStatus::Success)
                })
                .cloned()
                .collect();

            if !blocked_by.is_empty() {
                statuses.insert(name.clone(), TaskStatus::Skipped);
                results.push(TaskResult {
                    task: name,
                    status: TaskStatus::Skipped,
                    message: Some(format!(
                        "Zablokowane przez nieudane lub pominięte zależności: {}",
                        blocked_by.join(", ")
                    )),
                });
                continue;
            }

            match runner(task) {
                Ok(()) => {
                    statuses.insert(name.clone(), TaskStatus::Success);
                    results.push(TaskResult {
                        task: name,
                        status: TaskStatus::Success,
                        message: None,
                    });
                }
                Err(error) => {
                    statuses.insert(name.clone(), TaskStatus::Failed);
                    results.push(TaskResult {
                        task: name,
                        status: TaskStatus::Failed,
                        message: Some(error),
                    });
                }
            }
        }

        Ok(ExecutionReport { results })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::Task;

    fn task(name: &str, dependencies: &[&str]) -> Task {
        Task {
            name: name.into(),
            dependencies: dependencies.iter().map(|value| value.to_string()).collect(),
        }
    }

    #[test]
    fn executes_tasks_in_dependency_order() {
        let plan = BuildPlan {
            tasks: vec![
                task("package", &["compile"]),
                task("compile", &["configure"]),
                task("configure", &[]),
            ],
        };

        let mut executed = Vec::new();

        let report = Executor::execute(&plan, |task| {
            executed.push(task.name.clone());
            Ok(())
        })
        .unwrap();

        assert_eq!(executed, vec!["configure", "compile", "package"]);
        assert!(report.is_success());
        assert_eq!(report.count(TaskStatus::Success), 3);
    }

    #[test]
    fn skips_tasks_depending_on_failure() {
        let plan = BuildPlan {
            tasks: vec![
                task("configure", &[]),
                task("compile", &["configure"]),
                task("package", &["compile"]),
            ],
        };

        let report = Executor::execute(&plan, |task| {
            if task.name == "configure" {
                Err("configuration failed".into())
            } else {
                Ok(())
            }
        })
        .unwrap();

        assert_eq!(report.count(TaskStatus::Failed), 1);
        assert_eq!(report.count(TaskStatus::Skipped), 2);
        assert!(!report.is_success());
    }

    #[test]
    fn independent_tasks_can_continue_after_failure() {
        let plan = BuildPlan {
            tasks: vec![
                task("compile", &[]),
                task("documentation", &[]),
                task("package", &["compile"]),
            ],
        };

        let mut executed = Vec::new();

        let report = Executor::execute(&plan, |task| {
            executed.push(task.name.clone());

            if task.name == "compile" {
                Err("compiler failed".into())
            } else {
                Ok(())
            }
        })
        .unwrap();

        assert_eq!(executed, vec!["compile", "documentation"]);
        assert_eq!(report.count(TaskStatus::Failed), 1);
        assert_eq!(report.count(TaskStatus::Success), 1);
        assert_eq!(report.count(TaskStatus::Skipped), 1);
    }

    #[test]
    fn rejects_invalid_plan_before_execution() {
        let plan = BuildPlan {
            tasks: vec![task("package", &["missing"])],
        };

        let mut called = false;

        let result = Executor::execute(&plan, |_| {
            called = true;
            Ok(())
        });

        assert!(matches!(result, Err(PlanError::UnknownDependency { .. })));
        assert!(!called);
    }

    #[test]
    fn accepts_empty_plan() {
        let plan = BuildPlan { tasks: vec![] };

        let report = Executor::execute(&plan, |_| Ok(())).unwrap();

        assert!(report.is_success());
        assert_eq!(report.results.len(), 0);
    }
}
