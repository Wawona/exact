import QtQuick
import org.asteroid.controls

// The shared plan supplies every cell and its measured layout rectangle.
// qml-asteroid has no stock text keypad component; use its Label with Qt's
// native accessible pointer/focus control, as a reusable compact key.
Item {
    id: root
    required property string presentationToken
    property string captureEpoch: ""
    property bool strictAuthority: true
    property bool strictMode: false
    required property var rowModel
    required property var scrollModel
    required property var scrollPort
    property bool nativeScrollSettling: false
    required property var pageIndicators
    required property var gesture
    required property var backgrounds
    required property var nativeViewFactories
    signal pressRequested(string token, double node, double generation)
    signal viewRequested(string token,double node,double generation,string event,var args)
    signal swipeBegin(string token,double node,double generation,double x,double y)
    signal swipeMove(double x,double y)
    signal swipeEnd(double x,double y)
    signal swipeCancel()
    signal contactBegin()
    signal contactEnd()
    signal scrollMotionBegin()
    signal strictScrollBegin(string token,double x,double y,bool valid)
    signal strictScrollCancel(string token)
    signal scrollMotionEnd()
    signal scrollRequested(string token,double node,double generation,double offset)
    signal scrollSampled(string token,double node,double generation,double offset)
    Label { id: nativeGlyphAppearance; visible: false }
    function glyphUrl(svg,ink) {
        const color = "#" + String(ink || nativeGlyphAppearance.color).slice(-6)
        return "data:image/svg+xml," + encodeURIComponent(svg.replace(/currentColor/g,color))
    }
    Repeater {
        model: root.backgrounds.filter(item=>!item.scrolling)
        Rectangle {
            required property var modelData
            x: modelData.rect[0]
            y: modelData.rect[1]
            width: modelData.rect[2]
            height: modelData.rect[3]
            color: modelData.color
        }
    }
    Component {
        id: nativeCell
        Loader {
            id: cell
            required property var rowData
            // A native press is bound to the actual displayed frame and row
            // incarnation at contact, never retargeted by a later model update.
            objectName: "native-capture-owner-" + rowData.node
            property var capturedPress: null
            readonly property bool hasCapturedPress: capturedPress !== null
            readonly property string capturedPresentationToken: hasCapturedPress ? capturedPress.token : ""
            function beginPress() {
                if (root.strictMode) {
                    capturedPress = root.strictAuthority ? { token: root.presentationToken, node: rowData.node, generation: rowData.generation, capture:root.captureEpoch } : null
                }
                root.contactBegin()
            }
            function cancelPress() {
                capturedPress = null
                root.contactEnd()
            }
            function clickedPress() {
                if (!root.strictMode) {
                    activateCurrent()
                    return
                }
                const captured = capturedPress
                capturedPress = null
                if (captured !== null && root.strictAuthority && captured.capture === root.captureEpoch)
                    root.pressRequested(captured.token, captured.node, captured.generation)
            }
            function activateCurrent() {
                // Keyboard and accessibility activation are instantaneous
                // native events; take their identity at this event.
                if (rowData.enabled && (!root.strictMode || root.strictAuthority))
                    root.pressRequested(root.presentationToken, rowData.node, rowData.generation)
            }
            Connections { target:root; function onCaptureEpochChanged(){ cell.capturedPress=null } }
            x: rowData.rect[0]
            y: rowData.rect[1]
            width: rowData.rect[2]
            height: rowData.rect[3]
            sourceComponent: rowData.kind === "text" ? (rowData.native_page_header ? pageTitle : readout) : (rowData.kind === "icon" ? (rowData.svg ? passiveVector : passiveIcon) : (rowData.kind === "native-view" ? provider :
                (rowData.icons && rowData.icons.length === 1 && rowData.icons[0].slot === "atomic" ? atomicKey :
                (rowData.control_kind === "list-row" ? listKey : key))))
            Component {
                id: passiveVector
                Image {
                    objectName: "native-passive-icon-" + cell.rowData.node
                    readonly property string canonicalAssetName: cell.rowData.asset
                    readonly property bool nativeGlyphReady: status === Image.Ready
                    source: root.glyphUrl(cell.rowData.svg,cell.rowData.ink)
                    fillMode: Image.PreserveAspectFit
                    sourceSize.width: width
                    sourceSize.height: height
                    Accessible.ignored: true
                }
            }
            Component {
                id: passiveIcon
                Icon {
                    objectName: "native-passive-icon-" + cell.rowData.node
                    name: cell.rowData.asset
                    Accessible.ignored: true
                }
            }
            Component {
                id: provider
                Item {
                    id: mount
                    objectName: "native-view-" + cell.rowData.node
                    clip: true
                    readonly property bool providerReady: fixture.status === Loader.Ready && fixture.item !== null
                    Loader {
                        id: fixture
                        anchors.fill: parent
                        sourceComponent: root.nativeViewFactories[cell.rowData.package + ":" + cell.rowData.tag] || null
                    }
                    Binding { target: fixture.item; property: "rowData"; value: cell.rowData; when: fixture.item !== null }
                    Binding { target: fixture.item; property: "presentationToken"; value: root.presentationToken; when: fixture.item !== null }
                    Connections {
                        target: fixture.item
                        function onViewRequested(token,node,generation,event,args) {
                            root.viewRequested(token,node,generation,event,args)
                        }
                    }
                }
            }
            Component {
                id: pageTitle
                // The shared scene box is a title reserve. The real stock
                // PageHeader is passive paint around it, not another layout
                // or navigation root. Its physical shell spans the screen;
                // the native probe requires the actual glyph to fit the
                // Rust reserve before admitting the displayed scene.
                Item {
                    id: titleReserve
                    objectName: "native-text-" + cell.rowData.node
                    readonly property bool nativeStockPageHeader: true
                    Accessible.ignored: true
                    Item {
                        x: -cell.rowData.rect[0]
                        width: root.width
                        y: (titleReserve.height - stockHeader.height) / 2
                        height: stockHeader.height
                        PageHeader {
                            id: stockHeader
                            objectName: "native-stock-header-" + cell.rowData.node
                            text: cell.rowData.label
                            Accessible.role: Accessible.Heading
                            Accessible.name: text
                        }
                    }
                }
            }
            Component {
                id: readout
                Label {
                    objectName: "native-text-" + cell.rowData.node
                    text: cell.rowData.label
                    textFormat: Text.PlainText
                    color: cell.rowData.ink || "#ffffff"
                    horizontalAlignment: cell.rowData.alignment === 2 ? Text.AlignHCenter : (cell.rowData.alignment === 3 ? Text.AlignRight : Text.AlignLeft)
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: Math.max(1,Math.round(cell.rowData.font_size || Dims.defaultFontSize))
                    // Stock wearable Label elides a one-line caption at its
                    // actual native glyph boundary when it cannot fit above
                    // the legibility floor. Keep the full accessible name.
                    elide: Text.ElideRight
                    maximumLineCount: cell.rowData.clamp > 0 ? cell.rowData.clamp : 2147483647
                    wrapMode: cell.rowData.wrap ? Text.WordWrap : Text.NoWrap
                    clip: true
                    fontSizeMode: Text.FixedSize
                    font.weight: cell.rowData.font_weight || Font.Normal
                    font.letterSpacing: cell.rowData.spacing || 0
                    font.italic: cell.rowData.slant > 0
                    lineHeightMode: cell.rowData.line_height ? Text.FixedHeight : Text.ProportionalHeight
                    lineHeight: cell.rowData.line_height || 1.0
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
            }
            Component {
                id: atomicKey
                // A true stock AsteroidOS IconButton paints its internal glyph.
                // Exact owns the single admitted owner rectangle and action;
                // the zero-size atomic glyph is not a second hit target.
                IconButton {
                    id: atomicButton
                    objectName: "native-action-" + cell.rowData.node
                    readonly property string nativeControlKind: "atomic-icon"
                    iconName: cell.rowData.icons[0].asset
                    iconColor: cell.rowData.ink || "#ffffff"
                    pressedIconColor: iconColor
                    enabled: cell.rowData.enabled
                    activeFocusOnTab: enabled
                    Accessible.role: Accessible.Button
                    Accessible.name: cell.rowData.label
                    Accessible.focusable: enabled
                    Accessible.onPressAction: activate()
                    function activate() { cell.activateCurrent() }
                    onPressed: cell.beginPress()
                    onReleased: root.contactEnd()
                    onCanceled: cell.cancelPress()
                    onClicked: cell.clickedPress()
                    Keys.onSpacePressed: activate()
                    Keys.onReturnPressed: activate()
                }
            }
            // Both native row types consume the identical passive paint.
            // Exact supplies all row/caption/accessory boxes and selection.
            Component {
                id: measuredPaint
                Item {
                    id: measured
                    property bool held: false
                    property bool showKeyFeedback: false
                    Rectangle {
                        anchors.fill: parent
                        color: cell.rowData.background || "transparent"
                        radius: cell.rowData.radius || 0
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height)
                        height: width
                        radius: width / 2
                        color: "#19381f"
                        opacity: measured.showKeyFeedback && !cell.rowData.wide && measured.held ? 0.70 : 0
                    }
                    Repeater {
                        model: cell.rowData.icons || []
                        Loader {
                            id: iconCell
                            required property var modelData
                            x: modelData.rect[0]; y: modelData.rect[1]
                            width: modelData.rect[2]; height: modelData.rect[3]
                            opacity: cell.rowData.enabled ? (measured.held ? 0.6 : 1) : 0.4
                            sourceComponent: modelData.svg ? vectorGlyph : stockGlyph
                            Component {
                                id: stockGlyph
                                Icon {
                                    objectName: "native-icon-" + iconCell.modelData.node
                                    name: iconCell.modelData.asset
                                    Accessible.ignored: true
                                }
                            }
                            Component {
                                id: vectorGlyph
                                Image {
                                    objectName: "native-icon-" + iconCell.modelData.node
                                    readonly property string canonicalAssetName: iconCell.modelData.asset
                                    readonly property bool nativeGlyphReady: status === Image.Ready
                                    source: root.glyphUrl(iconCell.modelData.svg,iconCell.modelData.ink)
                                    fillMode: Image.PreserveAspectFit
                                    sourceSize.width: width
                                    sourceSize.height: height
                                    Accessible.ignored: true
                                }
                            }
                        }
                    }
                    Repeater {
                        model: cell.rowData.runs || []
                        Label {
                            required property var modelData
                            objectName: "native-caption-" + modelData.node
                            // Rust already measured this native font against the
                            // real available width. Do not repair layout by
                            // shrinking the glyph or silently truncating it.
                            // Explicit author clamp is preserved. Strict evidence
                            // still refuses native truncation; current Wawona
                            // catalog has no clamp and reflows its full names.
                            elide: modelData.clamp > 0 ? Text.ElideRight : Text.ElideNone
                            maximumLineCount: modelData.clamp > 0 ? modelData.clamp : 2147483647
                            wrapMode: modelData.wrap ? Text.WordWrap : Text.NoWrap
                            fontSizeMode: Text.FixedSize
                            clip: true
                            x: modelData.rect[0]; y: modelData.rect[1]
                            width: modelData.rect[2]; height: modelData.rect[3]
                            text: modelData.text
                            textFormat: Text.PlainText
                            color: modelData.ink || "#ffffff"
                            opacity: cell.rowData.enabled ? (measured.held ? 0.6 : 1) : 0.4
                            font.pixelSize: Math.max(1,Math.round(modelData.font_size || Dims.defaultFontSize))
                            font.weight: modelData.font_weight || Font.Normal
                            font.letterSpacing: modelData.spacing || 0
                            font.italic: modelData.slant > 0
                            lineHeightMode: modelData.line_height ? Text.FixedHeight : Text.ProportionalHeight
                            lineHeight: modelData.line_height || 1.0
                            horizontalAlignment: modelData.alignment === 2 ? Text.AlignHCenter : (modelData.alignment === 3 ? Text.AlignRight : Text.AlignLeft)
                            verticalAlignment: Text.AlignVCenter
                            Accessible.ignored: true
                        }
                    }
                    Label {
                        anchors.fill: parent
                        visible: !(cell.rowData.icons && cell.rowData.icons.length) && !(cell.rowData.runs && cell.rowData.runs.length)
                        text: cell.rowData.caption || cell.rowData.label
                        textFormat: Text.PlainText
                        color: cell.rowData.ink || "#ffffff"
                        horizontalAlignment: cell.rowData.alignment === 2 ? Text.AlignHCenter : (cell.rowData.alignment === 3 ? Text.AlignRight : (cell.rowData.wide ? Text.AlignRight : Text.AlignHCenter))
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: cell.rowData.wide ? Math.min(Math.max(Dims.defaultFontSize * 2.15, cell.rowData.font_size || 0), (cell.rowData.alignment === 2 ? height * 0.95 : height * 0.64), (width - rightPadding) / Math.max(1, text.length) / 0.65) : Math.min(Dims.defaultFontSize * 1.75, height * 0.72, width / Math.max(1, text.length) / 0.65)
                        rightPadding: cell.rowData.wide && horizontalAlignment === Text.AlignRight ? Dims.w(6.7) : 0
                        opacity: cell.rowData.enabled ? (measured.held ? 0.6 : 1) : 0.4
                    }
                }
            }
            Component {
                id: listKey
                // Stock ListRow + stock HighlightBar; no independent list,
                // layout measurements, sorting, or selection state.
                ListRow {
                    id: listButton
                    objectName: "native-action-" + cell.rowData.node
                    readonly property string nativeControlKind: "list-row"
                    rowMargin: 0
                    actionSlotPadding: 0
                    highlightBarEnabled: false
                    enabled: cell.rowData.enabled
                    activeFocusOnTab: enabled
                    Accessible.role: Accessible.Button
                    Accessible.name: cell.rowData.label
                    Accessible.focusable: enabled
                    Accessible.onPressAction: activate()
                    function activate() { cell.activateCurrent() }
                    Keys.onSpacePressed: activate()
                    Keys.onReturnPressed: activate()
                    Loader {
                        id: listPaint
                        anchors.fill: parent
                        sourceComponent: measuredPaint
                    }
                    Binding { target: listPaint.item; property: "held"; value: hit.containsPress; when: listPaint.item !== null }
                    HighlightBar {
                        id: hit
                        forceOn: !!cell.rowData.selected
                        Accessible.ignored: true
                        onPressed: cell.beginPress()
                        onReleased: root.contactEnd()
                        onCanceled: cell.cancelPress()
                        onClicked: cell.clickedPress()
                    }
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
                    function activate() { cell.activateCurrent() }
                    onPressed: cell.beginPress()
                    onReleased: root.contactEnd()
                    onCanceled: cell.cancelPress()
                    onClicked: cell.clickedPress()
                    Keys.onSpacePressed: activate()
                    Keys.onReturnPressed: activate()
                    Loader {
                        id: keyPaint
                        anchors.fill: parent
                        sourceComponent: measuredPaint
                    }
                    Binding { target: keyPaint.item; property: "held"; value: button.pressed; when: keyPaint.item !== null }
                    Binding { target: keyPaint.item; property: "showKeyFeedback"; value: true; when: keyPaint.item !== null }

                }
            }
        }
    }

    Repeater { model: root.rowModel; delegate: nativeCell }
    Flickable {
        id: nativeScroll
        objectName: "native-scroll-port"
        visible: root.scrollPort && root.scrollPort.rect !== undefined
        enabled: visible
        x: visible ? root.scrollPort.rect[0] : 0
        y: visible ? root.scrollPort.rect[1] : 0
        width: visible ? root.scrollPort.rect[2] : 0
        height: visible ? root.scrollPort.rect[3] : 0
        contentWidth: width
        contentHeight: visible ? root.scrollPort.content_height : 0
        clip: true
        property bool awaitingStrictFinal: false
        interactive: !root.strictMode || (!awaitingStrictFinal && (root.strictAuthority || motionOrigin !== null))
        flickableDirection: Flickable.VerticalFlick
        boundsBehavior: Flickable.StopAtBounds
        Repeater {
            model: root.backgrounds.filter(item=>item.scrolling)
            Rectangle {
                required property var modelData
                x:modelData.rect[0];y:modelData.rect[1]
                width:modelData.rect[2];height:modelData.rect[3]
                color:modelData.color
            }
        }
        Repeater { model: root.scrollModel; delegate: nativeCell }
        function interruptStrictMotion() {
            if (!root.strictMode || motionOrigin === null) return
            const origin = motionOrigin.token
            motionOrigin = null
            contactOrigin = null
            root.strictScrollCancel(origin)
            cancelFlick()
            awaitingStrictFinal = root.nativeScrollSettling
        }
        property bool applyingSharedOffset: false
        function syncOffset() {
            applyingSharedOffset = true
            if (visible && root.strictMode && root.scrollPort.strict_restore) {
                motionOrigin = null
                contactOrigin = null
                cancelFlick()
                contentY = root.scrollPort.offset
            } else if (visible && !moving && !root.nativeScrollSettling && Math.abs(contentY-root.scrollPort.offset)>0.01)
                contentY=root.scrollPort.offset
            applyingSharedOffset = false
        }
        Component.onCompleted: syncOffset()
        Connections {
            target:root
            function onScrollPortChanged(){nativeScroll.syncOffset()}
            function onNativeScrollSettlingChanged(){
                if (!root.nativeScrollSettling) nativeScroll.awaitingStrictFinal = false
                nativeScroll.syncOffset()
            }
        }
        // Observe actual native contact without taking Flickable's grab.
        property var motionOrigin: null
        property var contactOrigin: null
        PointHandler {
            id: scrollContact
            target: null
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchScreen | PointerDevice.Stylus
            onActiveChanged: {
                if (!root.strictMode) return
                if (active && nativeScroll.motionOrigin !== null) {
                    // A different physical contact interrupts the existing
                    // kinetic lifetime; it cannot lend samples to its ID.
                    nativeScroll.interruptStrictMotion()
                    return
                }
                if (active && root.strictAuthority) {
                    // Scene coordinates keep the original press invariant even
                    // if Flickable's content item moves before Begin.
                    const p = root.mapFromItem(null, point.scenePressPosition.x, point.scenePressPosition.y)
                    nativeScroll.contactOrigin = { token: root.presentationToken, x:p.x, y:p.y }
                } else if (!nativeScroll.moving) {
                    nativeScroll.contactOrigin = null
                }
            }
        }
        function beginStrictMotionIfNeeded() {
            if (!root.strictMode || applyingSharedOffset || root.scrollPort.strict_restore ||
                (motionOrigin !== null && root.nativeScrollSettling)) return
            const valid = motionOrigin === null && contactOrigin !== null && !awaitingStrictFinal
            if (valid) {
                motionOrigin = contactOrigin
                root.strictScrollBegin(motionOrigin.token,motionOrigin.x,motionOrigin.y,true)
            } else root.strictScrollBegin("",0,0,false)
        }
        onMovementStarted: {
            if (!root.strictMode) root.scrollMotionBegin()
            else beginStrictMotionIfNeeded()
        }
        onVisibleChanged: {
            if (!visible && motionOrigin !== null && root.strictMode) {
                root.strictScrollCancel(motionOrigin.token)
                motionOrigin = null
                awaitingStrictFinal = root.nativeScrollSettling
            }
        }
        onContentYChanged: {
            // Discrete wheel or platform movement may change the real offset
            // before movementStarted. Suspend authority at that first
            // observable divergence too; no unadmitted offset is actionable.
            if (root.strictMode && visible && !applyingSharedOffset && !root.scrollPort.strict_restore &&
                motionOrigin === null && Math.abs(contentY-root.scrollPort.offset)>0.1)
                beginStrictMotionIfNeeded()
            // The native toolkit lends the real motion sample. Geometry and
            // row widths are computed by Rust; this delegate has no contour
            // formulas or duplicate layout state.
            if (visible && moving && root.scrollPort.contour_motion)
                {
                    if (!root.strictMode)
                        root.scrollSampled(root.presentationToken,root.scrollPort.node,root.scrollPort.generation,contentY)
                    else if (motionOrigin !== null)
                        root.scrollSampled(motionOrigin.token,root.scrollPort.node,root.scrollPort.generation,contentY)
                }
        }
        onMovementEnded: {
            if (!root.strictMode) {
                if (visible)
                    root.scrollRequested(root.presentationToken,root.scrollPort.node,root.scrollPort.generation,contentY)
                root.scrollMotionEnd()
            } else if (motionOrigin !== null) {
                if (visible)
                    root.scrollRequested(motionOrigin.token,root.scrollPort.node,root.scrollPort.generation,contentY)
                else root.strictScrollCancel(motionOrigin.token)
                motionOrigin = null
                contactOrigin = null
                awaitingStrictFinal = root.nativeScrollSettling
                if (!awaitingStrictFinal) syncOffset()
            } else syncOffset()
        }
    }

    Repeater {
        model: root.pageIndicators
        PageDot {
            required property var modelData
            objectName: "native-page-indicator-" + modelData.node
            x:modelData.rect[0]; y:modelData.rect[1]
            width:modelData.rect[2]; height:modelData.rect[3]
            dotNumber:modelData.count
            currentIndex:modelData.index
            z: 10
        }
    }

    // Passive native horizontal gesture handler is an ancestor of the
    // actual child controls. A stationary tap still reaches its MouseArea.
    DragHandler {
        id: swipe
        enabled: root.gesture && root.gesture.rect !== undefined
        target: null
        xAxis.enabled: true
        yAxis.enabled: false
        grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.CanTakeOverFromHandlersOfDifferentType
        property bool tracking: false
        onActiveChanged: {
            if (active) {
                const p=centroid.pressPosition
                const r=root.gesture.rect
                tracking=p.x>=r[0] && p.x<r[0]+r[2] && p.y>=r[1] && p.y<r[1]+r[3]
                if (tracking) {
                    root.swipeBegin(root.presentationToken,root.gesture.node,root.gesture.generation,p.x,p.y)
                    root.swipeMove(centroid.position.x,centroid.position.y)
                }
            } else if (tracking) {
                tracking = false
                root.swipeEnd(centroid.position.x,centroid.position.y)
            }
        }
        onActiveTranslationChanged: if (active && tracking) root.swipeMove(centroid.position.x,centroid.position.y)
        onCanceled: if (tracking) { tracking = false; root.swipeCancel() }
    }
}
