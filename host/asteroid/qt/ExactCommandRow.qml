import QtQuick
import org.asteroid.controls

// Native settings/detail command: a label plus an action glyph on the right.
LabeledActionButton {
    id: row
    required property string presentationToken
    required property double nodeId
    required property double generation
    signal activated(string presentationToken, double nodeId, double generation)

    Accessible.role: Accessible.Button
    Accessible.focusable: row.enabled
    Accessible.name: row.text
    Accessible.onPressAction: { if (row.enabled) row.activated(row.presentationToken, row.nodeId, row.generation) }
    onClicked: activated(presentationToken, nodeId, generation)
}
