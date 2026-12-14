use crate::{
    tracker::{Routing, Ticket},
    workflow::Workflow,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::{Barrier, Semaphore};

struct Route {
    path: PathBuf,
    scope: String,
    active_states: Vec<String>,
    terminal_states: Vec<String>,
    labels: Vec<String>,
}

impl Route {
    fn new(path: &Path, workflow: &Workflow) -> Self {
        let tracker = &workflow.settings.tracker;
        let routing = tracker.routing();
        Self {
            path: path.into(),
            scope: tracker.scope().to_ascii_lowercase(),
            active_states: routing.active_states.to_vec(),
            terminal_states: routing.terminal_states.to_vec(),
            labels: routing.required_labels.to_vec(),
        }
    }

    fn matches(&self, ticket: &Ticket) -> bool {
        Routing {
            active_states: &self.active_states,
            terminal_states: &self.terminal_states,
            required_labels: &self.labels,
        }
        .matches(ticket)
    }
}

pub(super) const AMBIGUOUS: &str = "workflow_routing_ambiguous";
const CLAIMED: &str = "ticket_claimed_by_another_workflow";

type TicketKey = (String, String);

struct State {
    routes: Vec<Route>,
    owners: HashMap<TicketKey, HashSet<usize>>,
}

struct Shared {
    state: Mutex<State>,
    slots: Arc<Semaphore>,
    restored: Barrier,
}

pub(super) struct Member {
    shared: Arc<Shared>,
    index: usize,
    scope: String,
    claims: HashSet<String>,
    has_peers: bool,
}

impl Member {
    pub fn group<'a>(
        workflows: impl IntoIterator<Item = (&'a Path, &'a Workflow)>,
        limit: usize,
    ) -> Vec<Self> {
        let routes: Vec<_> = workflows
            .into_iter()
            .map(|(path, workflow)| Route::new(path, workflow))
            .collect();
        let scopes = routes
            .iter()
            .map(|route| route.scope.clone())
            .collect::<Vec<_>>();
        let has_peers = routes.len() > 1;
        let shared = Arc::new(Shared {
            restored: Barrier::new(routes.len()),
            slots: Arc::new(Semaphore::new(limit)),
            state: Mutex::new(State {
                routes,
                owners: HashMap::new(),
            }),
        });
        scopes
            .into_iter()
            .enumerate()
            .map(|(index, scope)| Self {
                shared: shared.clone(),
                index,
                scope,
                claims: HashSet::new(),
                has_peers,
            })
            .collect()
    }

    pub fn has_peers(&self) -> bool {
        self.has_peers
    }

    pub fn slots(&self) -> &Arc<Semaphore> {
        &self.shared.slots
    }

    pub async fn wait_until_restored(&self) {
        self.shared.restored.wait().await;
    }

    pub fn reload(&self, workflow: &Workflow) {
        let mut state = self.shared.state.lock().expect("workflow coordination");
        let route = &mut state.routes[self.index];
        *route = Route::new(&route.path, workflow);
    }

    pub fn ambiguous(&self, ticket: &Ticket) -> bool {
        self.has_peers
            && self.report_ambiguity(
                &self.shared.state.lock().expect("workflow coordination"),
                ticket,
            )
    }

    fn report_ambiguity(&self, state: &State, ticket: &Ticket) -> bool {
        let routes = &state.routes;
        let conflicts = routes
            .iter()
            .enumerate()
            .filter(|(index, route)| {
                *index != self.index && route.scope == self.scope && route.matches(ticket)
            })
            .map(|(_, route)| &route.path);
        let mut conflicts = conflicts.peekable();
        if conflicts.peek().is_none() {
            return false;
        }
        let workflows: Vec<_> = std::iter::once(&routes[self.index].path)
            .chain(conflicts)
            .collect();
        tracing::warn!(event = AMBIGUOUS, tracker = %self.scope,
            issue_id = %ticket.id, issue_identifier = %ticket.identifier, ?workflows);
        true
    }

    pub fn claim(
        &mut self,
        ticket: &Ticket,
        review_label: Option<&str>,
    ) -> Result<(), &'static str> {
        if !self.has_peers {
            return Ok(());
        }
        let reactivated = review_label.map(|label| {
            let mut routed = ticket.clone();
            routed.labels.push(label.into());
            routed
        });
        let mut state = self.shared.state.lock().expect("workflow coordination");
        if self.report_ambiguity(&state, reactivated.as_ref().unwrap_or(ticket)) {
            return Err(AMBIGUOUS);
        }
        let owners = state
            .owners
            .entry((self.scope.clone(), ticket.id.clone()))
            .or_default();
        if owners.iter().any(|owner| *owner != self.index) {
            return Err(CLAIMED);
        }
        owners.insert(self.index);
        self.claims.insert(ticket.id.clone());
        Ok(())
    }

    // Imported or operator-requested retries may overlap. Each must revalidate
    // routing and claim exclusivity before it can dispatch or follow a review.
    pub fn reserve_retry(&mut self, id: &str) {
        if self.has_peers && self.claims.insert(id.into()) {
            let mut state = self.shared.state.lock().expect("workflow coordination");
            state
                .owners
                .entry((self.scope.clone(), id.into()))
                .or_default()
                .insert(self.index);
        }
    }

    pub fn retain(&mut self, mut retained: impl FnMut(&str) -> bool) {
        self.claims.retain(|id| {
            if retained(id) {
                return true;
            }
            let mut state = self.shared.state.lock().expect("workflow coordination");
            let key = (self.scope.clone(), id.clone());
            let owners = state.owners.get_mut(&key).expect("reserved ticket");
            owners.remove(&self.index);
            if owners.is_empty() {
                state.owners.remove(&key);
            }
            false
        });
    }
}

impl Drop for Member {
    fn drop(&mut self) {
        self.retain(|_| false);
    }
}
