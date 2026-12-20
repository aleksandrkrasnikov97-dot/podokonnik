// Подоконник 6.1.4: подключённые устройства и их заряд
const connected = (devices || []).filter((d) => d.connected);
if (!connected.length) {
  return "Bluetooth";
}
return connected
  .map((d) => d.name + (d.batteryLevel != null ? " — " + d.batteryLevel + "%" : ""))
  .join("\n");
