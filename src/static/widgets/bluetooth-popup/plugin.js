const connectedDevices = devices.filter((d) => d.connected);

if (!connectedDevices.length) {
  return Icon({ name: "TbBluetooth" });
}

const deviceIcons = [];

for (let i = 0; i < connectedDevices.length; i++) {
  const d = connectedDevices[i];
  deviceIcons.push(Icon({ name: getIconNameForBTDevice(d) }));
  // Подоконник 6.1.4: заряд мыши, клавиатуры, наушников — рядом со значком (если устройство его сообщает)
  if (d.batteryLevel != null) {
    if (d.batteryLevel <= 15) {
      deviceIcons.push(" ", Icon({ name: "PiBatteryWarningFill" }));
    }
    deviceIcons.push(" " + d.batteryLevel + "%");
  }

  if (i !== connectedDevices.length - 1) {
    deviceIcons.push("  ");
  }
}

return [...deviceIcons, " ", Icon({ name: "TbBluetoothConnected" })];
