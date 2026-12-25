import QtQuick
import org.asteroid.controls

// The shared plan supplies every cell and its measured layout rectangle.
// qml-asteroid has no stock text keypad component; use its Label with Qt's
// native accessible pointer/focus control, as a reusable compact key.
Item {
    id: root
    required property string presentationToken
    required property var rowModel
    required property var gestureModel
    required property var backgrounds
    signal pressRequested(string token, double node, double generation)
    signal swipeBegin(string token,double node,double generation,double x,double y)
    signal swipeMove(double x,double y)
    signal swipeEnd(double x,double y)
    signal swipeCancel()
    signal contactBegin()
    signal contactEnd()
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
        model: root.rowModel
        Loader {
            id: cell
            required property var rowData
            x: rowData.rect[0]
            y: rowData.rect[1]
            width: rowData.rect[2]
            height: rowData.rect[3]
            sourceComponent: rowData.kind === "text" ? readout : key
            Component {
                id: readout
                Label {
                    text: cell.rowData.label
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
                    objectName: "native-action-" + cell.rowData.node
                    enabled: cell.rowData.enabled
                    activeFocusOnTab: enabled
                    Accessible.role: Accessible.Button
                    Accessible.name: cell.rowData.label
                    Accessible.description: cell.rowData.wide ? cell.rowData.caption || "" : ""
                    Accessible.focusable: enabled
                    Accessible.onPressAction: activate()
                    function activate() {
                        if (enabled)
                            root.pressRequested(root.presentationToken, cell.rowData.node,
                                                cell.rowData.generation)
                    }
                    onPressed: root.contactBegin()
                    onReleased: root.contactEnd()
                    onCanceled: root.contactEnd()
                    onClicked: activate()
                    Keys.onSpacePressed: activate()
                    Keys.onReturnPressed: activate()
                    Rectangle {
                        anchors.fill: parent
                        color: cell.rowData.background || "transparent"
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height)
                        height: width
                        radius: width / 2
                        color: "#19381f"
                        opacity: !cell.rowData.wide && button.pressed ? 0.70 : 0
                    }
                    Icon {
                        objectName: "native-icon-" + cell.rowData.node
                        anchors.centerIn: parent
                        width: Math.min(parent.width,parent.height)*0.76
                        height: width
                        name: cell.rowData.icon || ""
                        visible: name.length > 0
                        opacity: button.enabled ? (button.pressed ? 0.6 : 1) : 0.4
                    }
                    Label {
                        anchors.fill: parent
                        visible: !cell.rowData.icon
                        text: cell.rowData.caption || cell.rowData.label
                        horizontalAlignment: cell.rowData.alignment === 2 ? Text.AlignHCenter : (cell.rowData.alignment === 3 ? Text.AlignRight : (cell.rowData.wide ? Text.AlignRight : Text.AlignHCenter))
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: cell.rowData.wide ? Math.min(Math.max(Dims.defaultFontSize * 2.15, cell.rowData.font_size || 0), (cell.rowData.alignment === 2 ? height * 0.95 : height * 0.64), (width - rightPadding) / Math.max(1, text.length) / 0.65) : Math.min(Dims.defaultFontSize * 1.75, height * 0.72, width / Math.max(1, text.length) / 0.65)
                        rightPadding: cell.rowData.wide && horizontalAlignment === Text.AlignRight ? Dims.w(6.7) : 0
                        opacity: button.enabled ? (button.pressed ? 0.6 : 1) : 0.4
                    }
                }
            }
        }
    }

    Repeater {
        model: root.gestureModel
        Item {
            id: surface
            required property var rowData
            x: rowData.rect[0]; y: rowData.rect[1]
            width: rowData.rect[2]; height: rowData.rect[3]
            z: 100
            DragHandler {
                id: swipe
                target: null
                xAxis.enabled: true
                yAxis.enabled: false
                grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.CanTakeOverFromHandlersOfDifferentType
                property bool tracking: false
                onActiveChanged: {
                    if (active) {
                        tracking = true
                        root.swipeBegin(root.presentationToken,surface.rowData.node,surface.rowData.generation,surface.x+centroid.pressPosition.x,surface.y+centroid.pressPosition.y)
                        root.swipeMove(surface.x+centroid.position.x,surface.y+centroid.position.y)
                    } else if (tracking) {
                        tracking = false
                        root.swipeEnd(surface.x+centroid.position.x,surface.y+centroid.position.y)
                    }
                }
                onActiveTranslationChanged: if (active && tracking) root.swipeMove(surface.x+centroid.position.x,surface.y+centroid.position.y)
                onCanceled: { tracking = false; root.swipeCancel() }
            }
        }
    }
}
