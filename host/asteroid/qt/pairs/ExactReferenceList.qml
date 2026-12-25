import QtQuick
import org.asteroid.controls
import org.asteroid.utils
import ".."

// Ordered shared-plan reference list, not a complete Exact scene presenter.
// The native bridge supplies the real Rust NativeListModel and must reject
// unsupported items before mount. It owns presentation acknowledgements and
// passes the scene token, node and generation back with typed user intent.
Flickable {
    id: root
    required property string presentationToken
    required property var rows
    signal pressRequested(string token, double node, double generation)
    signal toggleRequested(string token, double node, double generation, bool checked)
    clip: true
    contentWidth: width
    contentHeight: column.implicitHeight

    Column {
        id: column
        width: root.width
        Repeater {
            model: root.rows
            Loader {
                required property var modelData
                width: column.width
                sourceComponent: modelData.kind === "text" ? plain
                    : modelData.kind === "navigation" ? navigation
                    : modelData.kind === "command" ? command
                    : modelData.kind === "toggle" ? toggle : unavailable
                Component {
                    id: plain
                    Label { width: parent.width; text: modelData.label; wrapMode: Text.WordWrap }
                }
                Component {
                    id: navigation
                    ExactActionRow {
                        width: parent.width
                        presentationToken: root.presentationToken
                        nodeId: modelData.node
                        generation: modelData.generation
                        title: modelData.label
                        enabled: modelData.enabled
                        onActivated: (token, node, generation) => root.pressRequested(token,node,generation)
                    }
                }
                Component {
                    id: command
                    ExactCommandRow {
                        width: parent.width
                        height: Dims.h(21)
                        presentationToken: root.presentationToken
                        nodeId: modelData.node
                        generation: modelData.generation
                        text: modelData.label
                        enabled: modelData.enabled
                        onActivated: (token, node, generation) => root.pressRequested(token,node,generation)
                    }
                }
                Component {
                    id: toggle
                    ExactSwitchRow {
                        width: parent.width
                        height: Dims.h(21)
                        presentationToken: root.presentationToken
                        nodeId: modelData.node
                        generation: modelData.generation
                        text: modelData.label
                        enabled: modelData.enabled
                        planChecked: modelData.checked
                        onRequested: (token, node, generation, checked) => root.toggleRequested(token,node,generation,checked)
                    }
                }
                Component {
                    id: unavailable
                    Label { text: qsTr("Unsupported native control"); width: parent.width }
                }
            }
        }
    }
}
