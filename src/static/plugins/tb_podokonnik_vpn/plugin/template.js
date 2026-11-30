if (!vpn) {
  return Icon({ name: "BsShieldSlash" });
}
if (vpn.busy) {
  return Icon({ name: "BsShield" });
}
return Icon({ name: vpn.connected ? "BsShieldFillCheck" : "BsShieldSlash" });
