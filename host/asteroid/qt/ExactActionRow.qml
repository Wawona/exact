import QtQuick
import org.asteroid.controls

// Native row adapter. The future host supplies a Contract node generation and
// consumes the event in the Rust session; this component keeps no app state.
ListItem {
    id: row
    required property double nodeId
    required property double generation
    signal activated(double nodeId, double generation)

    Accessible.role: Accessible.Button
    Accessible.focusable: row.enabled
    Accessible.name: row.title
    Accessible.onPressAction: { if (row.enabled) row.activated(row.nodeId, row.generation) }
    onClicked: activated(nodeId, generation)
}
