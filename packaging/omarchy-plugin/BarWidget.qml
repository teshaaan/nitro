// The NitroSense logo in the bar. Clicking it opens NitroSense, or brings
// its window to the front if it's already open. It runs nothing until
// clicked: no timers, no polling.
import QtQuick
import QtQuick.Effects
import qs.Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "nitrosense.launcher"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    hasVisualContent: true
    fixedWidth: button.vertical ? -1 : Style.bar.iconSlot
    fixedHeight: button.vertical ? Style.bar.iconSlot : -1
    tooltipText: strings.t("tooltip")
    onPressed: function(mouseButton) {
      root.bar.run("omarchy-launch-or-focus NitroSense -- uwsm-app -- nitro-gui")
    }

    Item {
      anchors.centerIn: parent
      width: Math.round(Style.font.body * 0.95)
      height: width
      scale: button.pressScale
      Behavior on scale { NumberAnimation { duration: Style.duration(90); easing.type: Easing.OutCubic } }

      // The logo is only used as a shape: it's painted in the bar's text
      // color, so it fits light and dark themes.
      Image {
        id: logo
        anchors.fill: parent
        source: Qt.resolvedUrl("logo.svg")
        fillMode: Image.PreserveAspectFit
        sourceSize.width: Math.round(width * Screen.devicePixelRatio)
        sourceSize.height: Math.round(height * Screen.devicePixelRatio)
        visible: false
        layer.enabled: true
      }
      Rectangle {
        anchors.fill: logo
        color: button.foreground
        layer.enabled: true
        layer.effect: MultiEffect {
          maskEnabled: true
          maskSource: logo
          maskThresholdMin: 0.5
          maskSpreadAtMin: 1.0
        }
      }
    }
  }
}
