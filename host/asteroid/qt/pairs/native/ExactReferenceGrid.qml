import QtQuick
import org.asteroid.controls

// The shared plan supplies every cell and its measured layout rectangle.
// qml-asteroid has no stock text keypad component; use its Label with Qt's
// native accessible pointer/focus control, as a reusable compact key.
Item {
    id: root
    required property string presentationToken
    required property var rows
    signal pressRequested(string token, double node, double generation)
    Repeater {
        model: root.rows
        Loader {
            id: cell
            required property var modelData
            x: modelData.rect[0]
            y: modelData.rect[1]
            width: modelData.rect[2]
            height: modelData.rect[3]
            sourceComponent: modelData.kind === "text" ? readout : key
            Component {
                id: readout
                Label {
                    text: cell.modelData.label
                    horizontalAlignment: Text.AlignRight
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: Math.min(Dims.defaultFontSize * 1.5, height * 0.85)
                    rightPadding: 5
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
            }
            Component {
                id: key
                MouseArea {
                    id: button
                    objectName: "native-action-" + cell.modelData.node
                    enabled: cell.modelData.enabled
                    activeFocusOnTab: enabled
                    Accessible.role: Accessible.Button
                    Accessible.name: cell.modelData.label
                    Accessible.focusable: enabled
                    Accessible.onPressAction: activate()
                    function activate() {
                        if (enabled)
                            root.pressRequested(root.presentationToken, cell.modelData.node,
                                                cell.modelData.generation)
                    }
                    onClicked: activate()
                    Keys.onSpacePressed: activate()
                    Keys.onReturnPressed: activate()
                    Label {
                        anchors.fill: parent
                        text: cell.modelData.label
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: Math.min(Dims.defaultFontSize * 1.6, height * 0.78)
                        opacity: button.enabled ? (button.pressed ? 0.6 : 1) : 0.4
                    }
                }
            }
        }
    }
}
