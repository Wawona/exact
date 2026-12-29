import QtQuick
import org.asteroid.controls

// The shared Rust plan is authoritative. A native user toggle is a request,
// not a second preference store. A backend projection can update planChecked
// without emitting a user action, including initial mount and rejected writes.
LabeledSwitch {
    id: row
    required property string presentationToken
    required property double nodeId
    required property double generation
    required property bool planChecked
    property bool ready: false
    property bool synchronizing: false
    signal requested(string presentationToken, double nodeId, double generation, bool value)

    function applyPlan() {
        synchronizing = true
        checked = planChecked
        synchronizing = false
    }

    Component.onCompleted: {
        applyPlan()
        ready = true
    }

    onPlanCheckedChanged: applyPlan()

    onCheckedChanged: {
        if (ready && !synchronizing && checked !== planChecked) {
            const desired = checked
            applyPlan()
            requested(presentationToken, nodeId, generation, desired)
        }
    }

    Accessible.role: Accessible.CheckBox
    Accessible.focusable: row.enabled
    Accessible.name: row.text
    Accessible.checkable: true
    Accessible.checked: row.planChecked
    Accessible.onPressAction: { if (row.enabled) row.requested(row.presentationToken, row.nodeId, row.generation, !row.planChecked) }
    Accessible.onToggleAction: { if (row.enabled) row.requested(row.presentationToken, row.nodeId, row.generation, !row.planChecked) }
}
