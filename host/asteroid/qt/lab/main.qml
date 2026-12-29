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
                presentationToken: "reference-lab"
                nodeId: 1
                generation: 1
                title: "Reference"
                iconName: "ios-information-circle-outline"
                onActivated: (presentation, node, generation) => console.info("native-row", presentation, node, generation)
            }
            ExactActionRow {
                presentationToken: "reference-lab"
                nodeId: 2
                generation: 1
                title: "Settings"
                iconName: "ios-settings-outline"
                onActivated: (presentation, node, generation) => console.info("native-row", presentation, node, generation)
            }
            ExactSwitchRow {
                height: Dims.h(21)
                presentationToken: "reference-lab"
                nodeId: 4
                generation: 1
                text: "Reference toggle"
                planChecked: false
                onRequested: (presentation, node, generation, value) => console.info("native-toggle-request", presentation, node, generation, value)
            }
            ExactCommandRow {
                height: Dims.h(21)
                presentationToken: "reference-lab"
                nodeId: 5
                generation: 1
                text: "Reference command"
                icon: "ios-arrow-forward"
                onActivated: (presentation, node, generation) => console.info("native-command", presentation, node, generation)
            }
            ExactActionRow {
                presentationToken: "reference-lab"
                nodeId: 3
                generation: 1
                title: "Return"
                iconName: "ios-arrow-back"
                onActivated: (presentation, node, generation) => console.info("native-row", presentation, node, generation)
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
