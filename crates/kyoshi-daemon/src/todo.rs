use crate::storage::Storage;
use kyoshi_core::{CommandError, Event, SessionId, TaskId, TodoList};

pub const MAX_TITLE_CHARS: usize = 120;

type Result = std::result::Result<Vec<Event>, CommandError>;

fn invalid(reason: &str) -> CommandError {
    return CommandError::Invalid {
        reason: reason.into(),
    };
}

fn clean_title(title: &str) -> std::result::Result<String, CommandError> {
    let t = title.trim();
    if t.is_empty() {
        return Err(invalid("task title is empty"));
    }

    return Ok(t.chars().take(MAX_TITLE_CHARS).collect());
}

/// The next pending task after `id` in list order, wrapping to the first pending one.
fn next_pending(list: &TodoList, id: TaskId) -> Option<TaskId> {
    let pos = list.tasks.iter().position(|t| t.id == id);
    let pending =
        |(i, t): (usize, &kyoshi_core::Task)| (!t.done && t.id != id).then_some((i, t.id));
    let after = list
        .tasks
        .iter()
        .enumerate()
        .filter_map(pending)
        .find(|(i, _)| pos.is_some_and(|p| *i > p));
    return after
        .or_else(|| list.tasks.iter().enumerate().find_map(pending))
        .map(|(_, id)| id);
}

/// Appends a task; it becomes active when nothing else is.
pub async fn add(s: &Storage, session: SessionId, title: &str) -> Result {
    let title = clean_title(title)?;
    let task = s.add_task(session, &title).await?;
    let mut events = vec![Event::TaskAdded { task: task.clone() }];
    if s.active_task(session).await?.is_none() {
        s.set_active_task(session, Some(task.id)).await?;
        events.push(Event::TaskActivated { id: Some(task.id) });
    }

    return Ok(events);
}

/// Ticks a task off. If it was active, the next pending task takes over.
pub async fn complete(s: &Storage, session: SessionId, id: TaskId) -> Result {
    let list = s.todo(session).await?;
    if !list.tasks.iter().any(|t| t.id == id) {
        return Err(CommandError::NotFound);
    }

    s.complete_task(session, id).await?;
    let mut events = vec![Event::TaskDone { id }];
    if list.active == Some(id) {
        events.push(promote(s, session, &list, id).await?);
    }

    return Ok(events);
}

pub async fn complete_active(s: &Storage, session: SessionId) -> Result {
    return match s.active_task(session).await? {
        Some(id) => complete(s, session, id).await,
        None => Err(CommandError::NotFound),
    };
}

pub async fn remove(s: &Storage, session: SessionId, id: TaskId) -> Result {
    let list = s.todo(session).await?;
    if !s.remove_task(session, id).await? {
        return Err(CommandError::NotFound);
    }

    let mut events = vec![Event::TaskRemoved { id }];
    if list.active == Some(id) {
        events.push(promote(s, session, &list, id).await?);
    }

    return Ok(events);
}

async fn promote(
    s: &Storage,
    session: SessionId,
    list: &TodoList,
    leaving: TaskId,
) -> std::result::Result<Event, CommandError> {
    let next = next_pending(list, leaving);
    s.set_active_task(session, next).await?;
    return Ok(Event::TaskActivated { id: next });
}

pub async fn set_active(s: &Storage, session: SessionId, id: Option<TaskId>) -> Result {
    if let Some(id) = id {
        match s.todo(session).await?.tasks.iter().find(|t| t.id == id) {
            None => return Err(CommandError::NotFound),
            Some(t) if t.done => return Err(invalid("task is already done")),
            Some(_) => {}
        }
    }

    s.set_active_task(session, id).await?;
    return Ok(vec![Event::TaskActivated { id }]);
}

/// Publishes the resulting full order, so unlisted tasks are accounted for.
pub async fn reorder(s: &Storage, session: SessionId, order: &[TaskId]) -> Result {
    s.reorder_tasks(session, order).await?;
    let order = s
        .todo(session)
        .await?
        .tasks
        .into_iter()
        .map(|t| t.id)
        .collect();
    return Ok(vec![Event::TasksReordered { order }]);
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: SessionId = SessionId(1);

    /// A fresh database opens with a planned session, #1.
    async fn store() -> Storage {
        return Storage::open_memory().await.unwrap();
    }

    fn titles(l: &TodoList) -> Vec<&str> {
        return l.tasks.iter().map(|t| t.title.as_str()).collect();
    }

    #[tokio::test]
    async fn first_added_task_becomes_active_later_ones_do_not() {
        let s = store().await;
        let e1 = add(&s, S, "  one ").await.unwrap();
        let e2 = add(&s, S, "two").await.unwrap();
        assert_eq!(e1.len(), 2);
        assert!(matches!(e1[1], Event::TaskActivated { id: Some(_) }));
        assert_eq!(e2.len(), 1);
        let l = s.todo(S).await.unwrap();
        assert_eq!(titles(&l), ["one", "two"]);
        assert_eq!(l.active, Some(l.tasks[0].id));
    }

    #[tokio::test]
    async fn titles_are_validated_and_truncated() {
        let s = store().await;
        assert!(add(&s, S, "   ").await.is_err());
        add(&s, S, &"x".repeat(500)).await.unwrap();
        assert_eq!(
            s.todo(S).await.unwrap().tasks[0].title.chars().count(),
            MAX_TITLE_CHARS
        );
    }

    #[tokio::test]
    async fn completing_the_active_task_promotes_the_next_pending() {
        let s = store().await;
        for t in ["a", "b", "c"] {
            add(&s, S, t).await.unwrap();
        }

        let ids: Vec<_> = s
            .todo(S)
            .await
            .unwrap()
            .tasks
            .iter()
            .map(|t| t.id)
            .collect();
        let ev = complete_active(&s, S).await.unwrap();
        assert_eq!(
            ev,
            [
                Event::TaskDone { id: ids[0] },
                Event::TaskActivated { id: Some(ids[1]) }
            ]
        );
        // Completing a non-active task leaves the active one alone.
        let ev = complete(&s, S, ids[2]).await.unwrap();
        assert_eq!(ev, [Event::TaskDone { id: ids[2] }]);
        // Last pending task: nothing left to promote.
        let ev = complete_active(&s, S).await.unwrap();
        assert_eq!(
            ev,
            [
                Event::TaskDone { id: ids[1] },
                Event::TaskActivated { id: None }
            ]
        );
        assert_eq!(s.todo(S).await.unwrap().active, None);
        assert_eq!(complete_active(&s, S).await, Err(CommandError::NotFound));
    }

    #[tokio::test]
    async fn promotion_prefers_later_tasks_then_wraps() {
        let s = store().await;
        for t in ["a", "b", "c"] {
            add(&s, S, t).await.unwrap();
        }

        let ids: Vec<_> = s
            .todo(S)
            .await
            .unwrap()
            .tasks
            .iter()
            .map(|t| t.id)
            .collect();
        set_active(&s, S, Some(ids[1])).await.unwrap();
        let ev = complete_active(&s, S).await.unwrap();
        assert_eq!(ev[1], Event::TaskActivated { id: Some(ids[2]) });
        let ev = complete_active(&s, S).await.unwrap();
        assert_eq!(ev[1], Event::TaskActivated { id: Some(ids[0]) });
    }

    #[tokio::test]
    async fn removing_the_active_task_promotes_too() {
        let s = store().await;
        add(&s, S, "a").await.unwrap();
        add(&s, S, "b").await.unwrap();
        let ids: Vec<_> = s
            .todo(S)
            .await
            .unwrap()
            .tasks
            .iter()
            .map(|t| t.id)
            .collect();
        let ev = remove(&s, S, ids[0]).await.unwrap();
        assert_eq!(
            ev,
            [
                Event::TaskRemoved { id: ids[0] },
                Event::TaskActivated { id: Some(ids[1]) }
            ]
        );
        assert_eq!(remove(&s, S, ids[0]).await, Err(CommandError::NotFound));
    }

    #[tokio::test]
    async fn set_active_rejects_missing_and_done_tasks() {
        let s = store().await;
        add(&s, S, "a").await.unwrap();
        add(&s, S, "b").await.unwrap();
        let ids: Vec<_> = s
            .todo(S)
            .await
            .unwrap()
            .tasks
            .iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(
            set_active(&s, S, Some(TaskId(999))).await,
            Err(CommandError::NotFound)
        );
        complete(&s, S, ids[1]).await.unwrap();
        assert!(matches!(
            set_active(&s, S, Some(ids[1])).await,
            Err(CommandError::Invalid { .. })
        ));
        assert_eq!(
            set_active(&s, S, None).await.unwrap(),
            [Event::TaskActivated { id: None }]
        );
    }

    #[tokio::test]
    async fn reorder_reports_the_full_resulting_order() {
        let s = store().await;
        for t in ["a", "b", "c"] {
            add(&s, S, t).await.unwrap();
        }

        let ids: Vec<_> = s
            .todo(S)
            .await
            .unwrap()
            .tasks
            .iter()
            .map(|t| t.id)
            .collect();
        let ev = reorder(&s, S, &[ids[2]]).await.unwrap();
        assert_eq!(
            ev,
            [Event::TasksReordered {
                order: vec![ids[2], ids[0], ids[1]]
            }]
        );
    }
}
