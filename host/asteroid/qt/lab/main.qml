import QtQuick
import org.asteroid.controls
import org.asteroid.utils
import ".."

// Independent native widget reference, not a Wawona product screen.
Application {
    id: lab
    centerColor: "#0044a6"
    outerColor: "#00010c"

    Flickable {
        anchors.fill: parent
        anchors.topMargin: header.height
        contentHeight: rows.implicitHeight
        contentWidth: width
        clip: true

        Column {
            id: rows
            width: parent.width
            ExactActionRow {
                nodeId: 1
                generation: 1
                title: "Reference"
                iconName: "ios-information-circle-outline"
                onActivated: (node, revision) => console.info("native-row", node, revision)
            }
            ExactActionRow {
                nodeId: 2
                generation: 1
                title: "Settings"
                iconName: "ios-settings-outline"
                onActivated: (node, revision) => console.info("native-row", node, revision)
            }
            ExactSwitchRow {
                height: Dims.h(21)
                nodeId: 4
                generation: 1
                text: "Reference toggle"
                planChecked: false
                onRequested: (node, revision, value) => console.info("native-toggle-request", node, revision, value)
            }
            ExactCommandRow {
                height: Dims.h(21)
                nodeId: 5
                generation: 1
                text: "Reference command"
                icon: "ios-arrow-forward"
                onActivated: (node, revision) => console.info("native-command", node, revision)
            }
            ExactActionRow {
                nodeId: 3
                generation: 1
                title: "Return"
                iconName: "ios-arrow-back"
                onActivated: (node, revision) => console.info("native-row", node, revision)
            }
        }
    }
    PageHeader {
        id: header
        text: "Native UI"
    }
    Component.onCompleted: console.info("watch-device", DeviceSpecs.hasRoundScreen,
                                         DeviceSpecs.flatTireHeight)
}
