# DLNA UPnP Media Server

A simple linux media server that serves media files over your lan network using UPnP and Simple Service Discovery Protocol (SSPD).

# Install

This requires a [Rust toolchain](https://rustup.rs/) and [just](https://just.systems/man/en/).

I use [fish](https://fishshell.com/) for my shell and the `.justfile` is setup for fish.

The install sets up a user systemd service.

```sh
just install <Media folder relative to $HOME>
```

# References

- [UPnP Device Architecture](https://upnp.org/specs/arch/UPnP-arch-DeviceArchitecture-v1.1.pdf)
- [UPnP Audio Video Tutorial](https://upnp.org/resources/documents/UPnP_AV_tutorial_July2014.pdf)
- [Sample Code](https://github.com/upnpforum/uca-devices/tree/master)
- [Simple Service Discovery Protocol](https://en.wikipedia.org/wiki/Simple_Service_Discovery_Protocol)
