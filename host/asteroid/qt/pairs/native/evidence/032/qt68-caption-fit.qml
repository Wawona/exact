import QtQuick
Item {
  width: 240; height: 240
  Repeater {
    model: [16,18,40]
    Item {
      required property int modelData; required property int index
      y:index*50; width:240; height:modelData
      Text {
        id: h
        width: 100; height: parent.height
        text:"9"; elide:Text.ElideNone; wrapMode:Text.NoWrap
        font.pixelSize:17; minimumPixelSize:13; fontSizeMode:Text.HorizontalFit
      }
      Text {
        id: b
        x:100; width:100; height:parent.height
        text:"9"; elide:Text.ElideNone; wrapMode:Text.NoWrap
        font.pixelSize:17; minimumPixelSize:13; fontSizeMode:Text.Fit
      }
      Timer {
        interval:100; running:true
        onTriggered: console.log("height",parent.height,"horizontal",h.contentWidth,h.contentHeight,h.truncated,"both",b.contentWidth,b.contentHeight,b.truncated)
      }
    }
  }
  Timer { interval:300; running:true; onTriggered:Qt.quit() }
}
