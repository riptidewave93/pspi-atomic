#!/usr/bin/python3
# Fake BlueZ for the launcher tests: the org.bluez objects of bluetoothd 5.88 on the bus in DBUS_SYSTEM_BUS_ADDRESS.
# Logs every call to $BT_STATE/log. BT_POWERED=1 starts powered, BT_ADAPTER=none has no adapter, BT_PAIRED=1 starts with
# the headphones paired, BT_CONNECTED=1 also connected, BT_DELAY is the seconds a Pair or Connect takes.
import os
import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

ADAPTER = "/org/bluez/hci0"
PROPS = "org.freedesktop.DBus.Properties"
DEVICE = "org.bluez.Device1"
DELAY = int(float(os.environ.get("BT_DELAY", "0.3")) * 1000)
log = open(os.environ["BT_STATE"] + "/log", "a", buffering=1)
objects = {}


class Failure(dbus.DBusException):
    def __init__(self, name, text):
        super().__init__(text)
        self._dbus_error_name = "org.bluez.Error." + name


class Node(dbus.service.Object):
    def __init__(self, path, ifaces):
        super().__init__(bus, path)
        self.path = dbus.ObjectPath(path)
        self.ifaces = ifaces
        objects[path] = self

    @dbus.service.method(PROPS, in_signature="ssv")
    def Set(self, iface, key, value):
        log.write(f"set {self.path} {key} {bool(value)}\n")
        if key == "Powered" and os.environ.get("BT_BLOCKED"):
            raise Failure("Blocked", "Blocked through rfkill")
        self.ifaces[iface][key] = value


class Root(Node):
    @dbus.service.method("org.freedesktop.DBus.ObjectManager", out_signature="a{oa{sa{sv}}}")
    def GetManagedObjects(self):
        seen = objects[ADAPTER].ifaces["org.bluez.Adapter1"]["Discovering"] if ADAPTER in objects else False
        return {p: o.ifaces for p, o in objects.items() if o.ifaces and (DEVICE not in o.ifaces or o.ifaces[DEVICE]["Paired"] or seen or o.seen)}


class Manager(Node):
    agent = None

    @dbus.service.method("org.bluez.AgentManager1", in_signature="os", sender_keyword="sender")
    def RegisterAgent(self, path, capability, sender=None):
        log.write(f"RegisterAgent {capability}\n")
        if Manager.agent:
            raise Failure("AlreadyExists", "Already Exists")
        Manager.agent = dbus.Interface(bus.get_object(sender, path, introspect=False), "org.bluez.Agent1")


class Adapter(Node):
    def discover(self, on):
        self.ifaces["org.bluez.Adapter1"]["Discovering"] = dbus.Boolean(on)

    @dbus.service.method("org.bluez.Adapter1")
    def StartDiscovery(self):
        log.write("StartDiscovery\n")
        if not self.ifaces["org.bluez.Adapter1"]["Powered"]:
            raise Failure("NotReady", "Resource Not Ready")
        self.discover(True)
        for o in objects.values():
            o.seen = True

    @dbus.service.method("org.bluez.Adapter1")
    def StopDiscovery(self):
        log.write("StopDiscovery\n")
        self.discover(False)

    @dbus.service.method("org.bluez.Adapter1", in_signature="o")
    def RemoveDevice(self, path):
        log.write(f"RemoveDevice {path}\n")
        objects.pop(path).remove_from_connection()


class Device(Node):
    seen = False
    pending = None

    def finish(self, key, ok):
        self.pending = None
        self.ifaces[DEVICE][key] = dbus.Boolean(True)
        ok()

    @dbus.service.method(DEVICE, async_callbacks=("ok", "fail"))
    def Pair(self, ok, fail):
        name = str(self.ifaces[DEVICE]["Alias"])
        log.write(f"Pair {name}\n")
        self.pending = fail
        done = lambda *a: (log.write(f"answer {[str(x) for x in a]}\n"), self.finish("Paired", ok))
        reject = lambda e: (log.write(f"rejected {e.get_dbus_name()}\n"), fail(Failure("AuthenticationFailed", "Authentication Failed")))
        pin = lambda code: done(code) if code == "0420" else reject(Failure("Rejected", "wrong"))
        if name == "Old Speaker":
            Manager.agent.RequestPinCode(self.path, reply_handler=pin, error_handler=reject)
        elif name == "Tilt Pad":
            Manager.agent.RequestConfirmation(self.path, dbus.UInt32(7421), reply_handler=done, error_handler=reject)
        elif name == "Pocket Keys":
            Manager.agent.DisplayPasskey(self.path, dbus.UInt32(60315), dbus.UInt16(0), reply_handler=lambda: None, error_handler=reject)
        elif name == "Quiet Box":
            GLib.timeout_add(DELAY, lambda: fail(Failure("ConnectionAttemptFailed", "Page Timeout")))
        else:
            GLib.timeout_add(DELAY, lambda: self.finish("Paired", ok))

    @dbus.service.method(DEVICE)
    def CancelPairing(self):
        log.write("CancelPairing\n")
        self.pending(Failure("AuthenticationCanceled", "Authentication Canceled"))

    @dbus.service.method(DEVICE, async_callbacks=("ok", "fail"))
    def Connect(self, ok, fail):
        log.write(f"Connect {self.ifaces[DEVICE]['Alias']}\n")
        if os.environ.get("BT_CONNECT") == "fail":
            GLib.timeout_add(DELAY, lambda: fail(Failure("Failed", "br-connection-page-timeout")))
            return
        GLib.timeout_add(DELAY, lambda: self.finish("Connected", ok))

    @dbus.service.method(DEVICE)
    def Disconnect(self):
        log.write(f"Disconnect {self.ifaces[DEVICE]['Alias']}\n")
        self.ifaces[DEVICE]["Connected"] = dbus.Boolean(False)


dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.bus.BusConnection(os.environ["DBUS_SYSTEM_BUS_ADDRESS"])
Root("/", {})
Manager("/org/bluez", {})
if os.environ.get("BT_ADAPTER") != "none":
    state = "off-blocked" if os.environ.get("BT_BLOCKED") else "on"
    Adapter(ADAPTER, {"org.bluez.Adapter1": {"Powered": dbus.Boolean(os.environ.get("BT_POWERED") == "1"), "Discovering": dbus.Boolean(False), "PowerState": state}})
    for i, (name, icon) in enumerate([
        ("Cloud Phones", "audio-headphones"), ("Old Speaker", "audio-card"), ("Pocket Keys", "input-keyboard"),
        ("Quiet Box", "input-gaming"), ("Tilt Pad", "input-gaming"), ("Bedroom TV", "video-display"), ("", ""),
    ]):
        mac = f"AA_BB_CC_00_00_{i:02X}"
        mine = i == 0 and os.environ.get("BT_PAIRED") == "1"
        props = {"Alias": name or mac.replace("_", "-"), "Paired": dbus.Boolean(mine), "Connected": dbus.Boolean(mine and os.environ.get("BT_CONNECTED") == "1"), "Trusted": dbus.Boolean(mine)}
        if name:
            props.update(Name=name, Icon=icon)
        ifaces = {DEVICE: props}
        if i == 0:
            ifaces["org.bluez.Battery1"] = {"Percentage": dbus.Byte(80)}
        Device(f"{ADAPTER}/dev_{mac}", ifaces)
name = dbus.service.BusName("org.bluez", bus)
open(os.environ["BT_STATE"] + "/ready", "w").close()
GLib.MainLoop().run()
