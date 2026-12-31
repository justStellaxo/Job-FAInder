//! Capture the notifications sent to AT-SPI before an editor is focused again.
use accesskit_atspi_common::{
    Adapter, AdapterCallback, AppContext, Event, InterfaceSet, NodeIdOrRoot, ObjectEvent, State,
};
use eframe::egui::accesskit::{ActionHandler, ActionRequest, Node, NodeId, Role, Tree, TreeUpdate};
use std::sync::mpsc;

const WINDOW: NodeId = NodeId(1);
const FIELD: NodeId = NodeId(2);

struct Recorder(mpsc::Sender<&'static str>);

impl AdapterCallback for Recorder {
    fn register_interfaces(&self, _: &Adapter, id: NodeId, interfaces: InterfaceSet) {
        if id == FIELD && interfaces != InterfaceSet::empty() {
            self.0.send("registered").unwrap();
        }
    }

    fn unregister_interfaces(&self, _: &Adapter, id: NodeId, interfaces: InterfaceSet) {
        if id == FIELD && interfaces != InterfaceSet::empty() {
            self.0.send("unregistered").unwrap();
        }
    }

    fn emit_event(&self, _: &Adapter, event: Event) {
        if let Event::Object {
            target: NodeIdOrRoot::Node(FIELD),
            event: ObjectEvent::StateChanged(state, value),
        } = event
        {
            let change = match (state, value) {
                (State::Defunct, true) => "defunct",
                (State::Defunct, false) => "available",
                (State::Focused, true) => "focused",
                _ => return,
            };
            self.0.send(change).unwrap();
        }
    }
}

struct NoActions;
impl ActionHandler for NoActions {
    fn do_action(&mut self, _: ActionRequest) {}
}

fn page(with_field: bool) -> TreeUpdate {
    let mut window = Node::new(Role::Window);
    let mut nodes = Vec::new();
    if with_field {
        window.push_child(FIELD);
        nodes.push((FIELD, Node::new(Role::TextInput)));
    }
    nodes.push((WINDOW, window));
    TreeUpdate {
        nodes,
        tree: Some(Tree::new(WINDOW)),
        focus: if with_field { FIELD } else { WINDOW },
    }
}

#[test]
fn returning_field_clears_the_cached_defunct_state_before_focus() {
    let (sender, events) = mpsc::channel();
    let mut adapter = Adapter::new(
        &AppContext::new(),
        Recorder(sender),
        page(true),
        true,
        Default::default(),
        NoActions,
    );
    assert_eq!(
        events.try_iter().collect::<Vec<_>>(),
        ["registered", "focused"]
    );
    for _ in 0..2 {
        adapter.update(page(false));
        adapter.update(page(true));
        // A repaint of the same editor must not announce it again.
        adapter.update(page(true));
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [
                "defunct",
                "unregistered",
                "registered",
                "available",
                "focused"
            ]
        );
    }
}
