import QtQuick
import org.asteroid.controls
import org.asteroid.utils
import ".."

// Native Qt reference runner. Real plan model comes from the Rust driver.
// No copied upstream app assets and no CPU texture.
Application {
    id: root
    // Sample the resolved foreground of the real stock Label, not a Wawona
    // color guess. Its appearance establishes the native surface contrast.
    Label { id: stockAppearance; visible: false }
    readonly property color stockForeground: stockAppearance.color
    property bool reserveGestures: false
    property int gestureReceipts: 0
    property string lastGesture: ""
    property alias nativeGestureBoundary: gestureArea.boundary
    BorderGestureArea {
        id: gestureArea
        anchors.fill: parent
        z: 100
        enabled: root.reserveGestures
        visible: enabled
        acceptsRight: enabled
        acceptsDown: enabled
        onGestureFinished: (gesture) => {
            root.lastGesture = gesture
            root.gestureReceipts += 1
        }
    }
    Component.onCompleted: console.info("native reference shape", DeviceSpecs.hasRoundScreen, DeviceSpecs.flatTireHeight)
    centerColor: "#b04d1c"
    outerColor: "#421c0a"
    // The single-label reference mode uses the stock native centered Label.
    // This lab mode does not yet project every shared layout box.
    Label {
        anchors.centerIn: parent
        horizontalAlignment: Text.AlignHCenter
        visible: !pairBridge.grid && pairBridge.rows.length === 1 && pairBridge.rows[0].kind === "text"
        text: visible ? pairBridge.rows[0].label : ""
    }
    Loader {
        anchors.fill: parent
        active: pairBridge.rows.length > 0
            && (pairBridge.grid || !(pairBridge.rows.length === 1 && pairBridge.rows[0].kind === "text"))
        sourceComponent: pairBridge.grid ? keypad : list
    }
    Component {
        id: list
        ExactReferenceList {
            presentationToken: pairBridge.token
            rows: pairBridge.rows
            onPressRequested: (token,node,generation) => pairBridge.press(token,node,generation)
            onToggleRequested: (token,node,generation,checked) => pairBridge.toggle(token,node,generation,checked)
        }
    }
    Component {
        id: keypad
        ExactReferenceGrid {
            presentationToken: pairBridge.token
            rowModel: pairBridge.rowModel
            scrollModel: pairBridge.scrollModel
            scrollPort: pairBridge.scrollPort
            pageIndicators: pairBridge.pageIndicators
            gesture: pairBridge.gesture
            backgrounds: pairBridge.backgrounds
            onPressRequested: (token,node,generation) => pairBridge.press(token,node,generation)
            onSwipeBegin: (token,node,generation,x,y) => pairBridge.beginSwipe(token,node,generation,x,y)
            onSwipeMove: (x,y) => pairBridge.sampleSwipe(x,y)
            onSwipeEnd: (x,y) => pairBridge.endSwipe(x,y)
            onSwipeCancel: () => pairBridge.cancelSwipe()
            onContactBegin: pairBridge.contactBegin()
            onContactEnd: pairBridge.contactEnd()
            onScrollMotionBegin: pairBridge.scrollMotionBegin()
            onScrollMotionEnd: pairBridge.scrollMotionEnd()
            onScrollRequested: (token,node,generation,offset) => pairBridge.settleScroll(token,node,generation,offset)
        }
    }
}
