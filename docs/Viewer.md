# Read MacRes from a browser

The viewer mirrors the current MacRes window. Switch tabs, change the graph range or choose a host on the Mac. Your browser sees the same view. It can zoom the picture, but cannot click controls, change settings, query history or run commands.

## Start and stop

1. On the Mac, open **Settings → Viewer**. Choose a free port. The examples below use `8787`.
2. Leave **Private HTTPS host** blank for direct access or SSH forwarding. Select **Enable**, then **Copy link**.
3. Close settings and open the private link on the same Mac. For another device, first use one of the connection options below.
4. Choose **Full size** to inspect small text or **Fit window** for the entire dashboard. On a phone or tablet, turn the device sideways or pinch to zoom.

The viewer is off by default. **Disable** stops it and revokes the link. A new viewer session gets a new link, including after a restart. To replace a link, disable and enable the viewer, then copy it again.

![Viewer settings showing the port, optional HTTPS hostname and session controls](Viewer.png)

## Configure from a local agent or Terminal

Run the [CLI](CLI.md) as the owner of the running MacRes app. Use `viewer` or `http` interchangeably. The first app window owns the local control socket. It needs an owner-only IPC directory and a socket path short enough for macOS (under 104 bytes including `/Library/Application Support/MacRes/IPC/viewer`). The HTTP server accepts only read requests, even when a local agent can change settings.

```sh
macres viewer status --json --private
macres viewer configure --port 8787 --local-only
macres viewer enable
macres viewer copy-link
macres viewer disable
```

- `configure` saves port and hostname choices with the viewer off. Valid ports are 1024–65535. Use `--https-host metrics.example.com` for one private HTTPS proxy, or `--local-only` to clear a previous hostname. Both modes bind only to `127.0.0.1`.
- `enable` accepts the same options. Repeating it with the same settings keeps the current link. Disable before changing the address. If a new port is busy, the request fails and the previous saved address stays intact.
- `copy-link` puts a private link on the Mac clipboard. It never prints the key, including in JSON. Only use it if you intend to replace the clipboard. Clipboard managers or shared clipboards may keep a copy.
- `status --json` reports the port, optional hostname, whether the server is enabled, recent viewing activity and whether a private screen is open. `--private` omits the host value. `watching` indicates recent authenticated frame demand, not a user count.
- Exit codes are 0 for success, 1 for invalid arguments, 2 for a rejected operation and 3 for an unavailable or unconfirmed app response. For exit 3, check that the app is running and read `status` before retrying.

## Another computer over SSH

The HTTP listener binds only to `127.0.0.1` on the Mac. A loopback address always means the device opening the link. To use the same link from another computer, forward its local port over an existing trusted [SSH connection](https://man.openbsd.org/ssh#L) to the Mac running MacRes.

```sh
ssh -N -o ExitOnForwardFailure=yes -L 127.0.0.1:8787:127.0.0.1:8787 my-mac
```

Replace `my-mac` with the Mac’s SSH alias or `user@host`. Use the configured viewer port in both places. Keep the tunnel running and open the private link on that computer. Press **Control-C** to end the tunnel. If the local port is busy, change the first port and use that port in the link.

## Phone or iPad

In an SSH client that supports local forwarding, connect to the Mac running MacRes. Set the local listener to `127.0.0.1:8787` and the destination to `127.0.0.1:8787` on the Mac. Open the copied link in the device’s browser. Some mobile SSH clients suspend tunnels when backgrounded. In that case use the client’s built-in browser, if available, or an existing private HTTPS proxy.

## Tailscale Serve

If the Mac and the viewing device are already on the same trusted tailnet, [Tailscale Serve](https://tailscale.com/docs/reference/tailscale-cli/serve) can provide private HTTPS. Check your access rules and existing routes first. Avoid changing a route used by another app. Use the SSH option if the hostname is already serving something else.

1. Check `tailscale serve status` and identify the Mac’s dedicated HTTPS hostname. Give only trusted viewers access. Keep public access off.
2. Set **Private HTTPS host** to the exact name, such as `studio.example-tailnet.ts.net`. Enable the viewer and leave the MacRes window open. The CLI equivalent is `macres viewer enable --port 8787 --https-host studio.example-tailnet.ts.net`. Replace the example name with yours.
3. On an unused HTTPS endpoint, run `tailscale serve --https=443 http://127.0.0.1:8787` in the foreground. Check the HTTPS address it reports. Copy the private viewer link from MacRes and open it in the other device’s browser while connected to the tailnet.
4. Disable the viewer to revoke the link and press **Control-C** in the forwarding terminal when finished. Check `tailscale serve status` again.

## Existing private HTTPS proxy

Set **Private HTTPS host** to one dedicated lowercase DNS name, such as `metrics.example.com`. Omit the scheme, port, path and wildcard. The copied link now uses that HTTPS address. This setting allows the hostname and its exact HTTPS origin. The MacRes listener stays on loopback.

Your existing proxy must handle HTTPS and restrict access to trusted viewers. Serve the viewer at the root of a dedicated host and forward requests locally to `http://127.0.0.1:8787`. Preserve either the configured host or the loopback upstream host, plus the `X-MacRes-Key` request header. Disable caching, response transformations and logging of request credentials. The viewer accepts at most 8 KiB of request headers. After authenticating the user at your proxy, omit unnecessary cookies and proxy credentials from the upstream request. Keep the upstream private. MacRes does not provision certificates, configure the proxy or open a LAN listener.

If a sign-in page strips the end of the link, complete sign-in, check the browser address, then paste the original private link into the locked viewer on that address.

## Privacy and performance

- Treat the entire link as a password. Anyone with the link and network access to the viewer can see the window, including visible process names, host labels, searches and Byte messages. Share it through a trusted private channel. Avoid pasting it into logs, command lines or shared documents.
- The part after `#` contains a fresh random key. The viewer page removes it from the address bar, keeps it in memory and sends it in a header when requesting an image. Reloading the page can require the link again. The proxy can see the header and image data. Use only a proxy you trust.
- MacRes reads its own rendered window. No desktop capture or Screen Recording permission is needed. The dashboard, machine details with top processes and instrument charts are visible. Settings, the host editor, process details and the guide pause sharing and clear the server’s previous image. The browser removes the previous frame on its next refresh. Images already received by a browser cannot be recalled.
- The app requests an image only for an authenticated viewer. Multiple viewers share a frame at the selected sampling interval, at most twice per second. Large windows are reduced for transmission. Encoding runs on a background thread. Hidden browser tabs stop requesting frames.
- If the viewer is waiting, bring the MacRes window forward or reduce its size. If it shows **Offline**, check the tunnel or proxy. If it shows **Locked**, copy a fresh link from the running MacRes window.
