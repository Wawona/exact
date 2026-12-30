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
    readonly property font stockLabelFont: stockAppearance.font
    // Native measurement only: a real stock Asteroid ListItem at this
    // DeviceSpecs/viewport. Never painted, never actionable, no app state.
    ListItem { id: stockAdaptiveRow; visible: false; Accessible.ignored: true; title: "Ag"; iconName: "ios-add" }
    property alias stockAdaptiveRowProbe: stockAdaptiveRow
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
    // Independent registered fixture provider only. The reusable grid does
    // not know these app-specific controls or event semantics.
    Component {
        id: nativeStatusProvider
        LabeledActionButton {
            property var rowData: ({props:{},node:0,generation:0,label:""})
            property string presentationToken
            signal viewRequested(string token,double node,double generation,string event,var args)
            objectName: "native-action-" + rowData.node
            Component.onCompleted: console.info("native registered fixture mounted")
            Component.onDestruction: console.info("native registered fixture retired")
            text: rowData.props.status || ""
            icon: "ios-play"
            Accessible.role: Accessible.Button
            Accessible.name: rowData.label
            Accessible.focusable: true
            Accessible.onPressAction: viewRequested(presentationToken,rowData.node,rowData.generation,"changed",["Tapped"])
            onClicked: viewRequested(presentationToken,rowData.node,rowData.generation,"changed",["Tapped"])
        }
    }
    Component {
        id: keypad
        ExactReferenceGrid {
            presentationToken: pairBridge.token
            captureEpoch: pairBridge.captureEpoch
            strictAuthority: pairBridge.strictAuthority
            strictMode: pairBridge.strictMode
            strictPhysicalOrigin: pairBridge.strictPhysicalOrigin
            strictPhysicalDown: pairBridge.strictPhysicalDown
            strictRecoveryPending: pairBridge.strictRecoveryPending
            rowModel: pairBridge.rowModel
            scrollModel: pairBridge.scrollModel
            scrollPort: pairBridge.scrollPort
            nativeScrollSettling: pairBridge.scrollSettling
            pageIndicators: pairBridge.pageIndicators
            gesture: pairBridge.gesture
            backgrounds: pairBridge.backgrounds
            nativeViewFactories: Object.assign({"local/watch:local-s5-watch-watch-status": nativeStatusProvider}, pairAppNativeViewFactories)
            onPressRequested: (token,node,generation) => pairBridge.press(token,node,generation)
            onViewRequested: (token,node,generation,event,args) => pairBridge.nativeViewEvent(token,node,generation,event,args)
            onSwipeBegin: (token,node,generation,x,y) => pairBridge.beginSwipe(token,node,generation,x,y)
            onSwipeMove: (x,y) => pairBridge.sampleSwipe(x,y)
            onSwipeEnd: (x,y) => pairBridge.endSwipe(x,y)
            onSwipeCancel: () => pairBridge.cancelSwipe()
            onContactBegin: pairBridge.contactBegin()
            onContactEnd: pairBridge.contactEnd()
            onScrollMotionBegin: pairBridge.scrollMotionBegin()
            onStrictScrollBegin: (token,x,y,valid) => pairBridge.strictScrollBegin(token,x,y,valid)
            onStrictScrollCancel: (token) => pairBridge.strictScrollCancel(token)
            onScrollMotionEnd: pairBridge.scrollMotionEnd()
            onScrollRequested: (token,node,generation,offset) => pairBridge.settleScroll(token,node,generation,offset)
            onScrollSampled: (token,node,generation,offset) => pairBridge.sampleScroll(token,node,generation,offset)
        }
    }
}
