import QtQuick
import org.asteroid.controls

// The shared plan supplies every cell and its measured layout rectangle.
// qml-asteroid has no stock text keypad component; use its Label with Qt's
// native accessible pointer/focus control, as a reusable compact key.
Item {
    id: root
    required property string presentationToken
    required property var rows
    required property var backgrounds
    signal pressRequested(string token, double node, double generation)
    Repeater {
        model: root.backgrounds
        Rectangle {
            required property var modelData
            x: modelData.rect[0]
            y: modelData.rect[1]
            width: modelData.rect[2]
            height: modelData.rect[3]
            color: modelData.color
        }
    }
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
                    Accessible.description: cell.modelData.wide ? cell.modelData.caption || "" : ""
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
                    Rectangle {
                        anchors.fill: parent
                        color: cell.modelData.background || "transparent"
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height)
                        height: width
                        radius: width / 2
                        color: "#19381f"
                        opacity: !cell.modelData.wide && button.pressed ? 0.70 : 0
                    }
                    Icon {
                        objectName: "native-icon-" + cell.modelData.node
                        anchors.centerIn: parent
                        width: Math.min(parent.width,parent.height)*0.76
                        height: width
                        name: cell.modelData.icon || ""
                        visible: name.length > 0
                        opacity: button.enabled ? (button.pressed ? 0.6 : 1) : 0.4
                    }
                    Label {
                        anchors.fill: parent
                        visible: !cell.modelData.icon
                        text: cell.modelData.caption || cell.modelData.label
                        horizontalAlignment: cell.modelData.alignment === 2 ? Text.AlignHCenter : (cell.modelData.alignment === 3 ? Text.AlignRight : (cell.modelData.wide ? Text.AlignRight : Text.AlignHCenter))
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: cell.modelData.wide ? Math.min(Math.max(Dims.defaultFontSize * 2.15, cell.modelData.font_size || 0), (cell.modelData.alignment === 2 ? height * 0.95 : height * 0.64), (width - rightPadding) / Math.max(1, text.length) / 0.65) : Math.min(Dims.defaultFontSize * 1.75, height * 0.72, width / Math.max(1, text.length) / 0.65)
                        rightPadding: cell.modelData.wide && horizontalAlignment === Text.AlignRight ? Dims.w(6.7) : 0
                        opacity: button.enabled ? (button.pressed ? 0.6 : 1) : 0.4
                    }
                }
            }
        }
    }
}
