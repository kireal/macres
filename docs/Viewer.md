# Read MacRes from a browser

Open the dashboard on a phone, tablet or computer. **Explore** is the initial view. Each browser has its own controls for navigating the readings. The Mac keeps its own screen, sampling interval and settings.

Explore follows the [theme and companion](Themes.md) selected on the Mac. The next dashboard update reflects changes to the theme and **Settings → Advisor**. With Advisor off, charts use the guide’s space and you can still inspect samples and replay readings. Hiding the desktop panel with `B` leaves the browser guide available. The examples below use Night Pixel and Byte.

For a [local theme](Themes.md#extend-the-collection), anyone with your active viewing link can see its colors, chart style, guide text and artwork. Explore receives small previews of the active artwork after authentication. The original PNGs, filenames and local folder stay on the Mac. Switching themes refreshes those previews. Mirror shows the rendered window.

In [Winamp Classic](Themes.md#read-winamp-classic-charts), tap a bright LED tick to inspect the peak in its column. The network and disk charts show downloads and reads above the center line, uploads and writes below it. Replay keeps curves for comparing machines on one scale.

Explore arranges charts for the browser’s screen size. Switch to Mirror to see the [tile layout](Guide.md#arrange-tiles-on-this-mac) you chose on the Mac. Both views are read-only.

- Choose **This Mac** or **Swarm**. Use the **Swarm** tab to open a machine. **‹ Swarm** returns to the combined charts.
- Choose **30s**, **1m** or **5m**. Tap a title to expand its chart, then select it again to return. Slide across a chart to inspect that instant on all charts. A mouse and the arrow keys work too. **Live** or Esc clears the cursor. When enabled, the guide describes the measured point. The one-minute view labels isolated bursts. Tap a label or its dot to select the recorded peak.
- Choose **Swarm → Replay** to compare up to five minutes of activity from the existing charts. Tap or slide along any row, or use the slider and arrow keys. All machines share a time cursor and scale. **Disk** adds reads and writes. **Net** adds downloads and uploads. Replay compares the nearest available samples, excludes nested guests and shows how many hosts reported. A dash marks a missing reading. **Latest** follows new samples. Select **Replay** again or press Esc to return to the dashboard.
- Choose **Processes**, **Containers** or **Swarm** below the graphs. The machine list keeps this Mac first and sorts the remaining hosts by name. Process CPU refers to the selected host, or the entire contributing Swarm in the combined dashboard. A container using one core shows 100%. Select a process in the combined list to open its machine.
- Use **Mirror** for the exact MacRes window, including the graph range and tabs selected on the Mac. **Full size** lets you pan over small text. **Fit window** shows the entire window. Select **Explore** to return to the interactive charts.

All browser controls affect only that browser. There is no remote keyboard or mouse, settings editor, history query, host management or shell. A remote page cannot initiate a new SSH connection or enable monitoring.

![Read-only Swarm dashboard with Byte, the busiest processes, machine list and charts](Explore.png)

<p>
  <img src="ExploreHost.png" width="294" alt="Phone view of one host and its CPU leaders">
  <img src="ExplorePoint.png" width="294" alt="Inspecting a network point with Byte on a phone">
  <img src="ExploreReplay.png" width="294" alt="Phone replay with a common CPU cursor, a gap and Byte’s comparison of four simulated machines">
</p>

*These examples use simulated readings in WebKit at desktop and phone sizes.*

## Start and stop

1. On the Mac, open **Settings → Viewer**. Choose a free port. The examples below use `8787`.
2. Leave **Private HTTPS host** blank for direct access or SSH forwarding. Select **Enable**, then **Copy link**.
3. Close settings and open the private link on the same Mac. For another device, first use one of the connection options below.
4. A working link starts in Explore. If the sign-in screen appears, check the address and paste the complete private viewer link.

The viewer is off by default. **Disable** stops it and revokes the link. A new viewer session gets a new link, including after a restart. To replace a link, disable and enable the viewer, then copy it again.

![Viewer settings showing the port, optional HTTPS hostname and session controls](Viewer.png)

### Use it from the Home Screen

For a private HTTPS address, sign in at the root of the site first. Add that clean address to the Home Screen using the browser’s share menu. Open the shortcut and paste the current link into the locked viewer. The [web app manifest](../src/viewer/app.webmanifest) requests a standalone window and always starts at `/`. Home Screen behavior depends on the device and browser. See [WebKit’s overview](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/). The shortcut contains no viewer key. Expect to reconnect after a restart or reload.

### Which readings appear

The browser Swarm shows only This Mac and saved hosts. Agent-reported fleets stay on the Mac. Explore uses the app’s existing measurements, including at most five minutes of chart data per monitored machine. Other machines remain **Not monitoring** unless Swarm is open or the owner enabled background monitoring. An authenticated viewer can keep top-process reporting active on existing samplers. It sees up to 32 local leaders, five per reporting remote host and the combined ranking. The Mac controls whether local process groups are combined.

**Usage**, **Tasks** and process trees are desktop views. While one is open on the Mac, both Mirror and Explore show **Viewing paused**. Return the Mac to its process list to resume. The browser cannot request a full process scan or read launch links, command hints or task descriptions. The existing top-process ranking in Explore uses its own data.

Containers are available only when the Mac is already collecting them. Open Containers on the Mac for its local engines, or enable the per-machine switch and keep that machine’s detail open on the Mac. The combined view has no independent container collector. Readings can be absent during warm-up, a pause, a gap or a disconnect.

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

- Treat the entire link as a password. Anyone with the link and network access to the viewer can browse monitored hosts, processor models, recent readings, process and available container names. They can also mirror visible searches and Byte messages. Share it through a trusted private channel. Avoid pasting it into logs, command lines or shared documents.
- The part after `#` contains a fresh random key. The viewer page removes it from the address bar, keeps it in memory and sends it in a header for `/inspect` and `/frame`. Reloading the page can require the link again. The proxy can see the header, readings and images. Use only a proxy you trust.
- MacRes reads its own rendered window. No desktop capture or Screen Recording permission is needed. The dashboard, machine details with top processes and instrument charts are visible. Settings, the host editor, process details, **Usage**, **Tasks**, process trees, Byte’s task answers, the guide, the archive **Report**, the **Agent Board**, [**Fleets**](Guide.md#monitor-a-fleet), Swarm question drafts and Byte’s archive answers pause sharing and clear the server’s cached readings and image. The browser removes the prior view on its next refresh. Data already received by a browser cannot be recalled.
- Explore reuses the sampled data without taking a screenshot. Mirror requests a window image only for an authenticated viewer. Each mode shares a snapshot across clients at the chosen sampling interval, at most twice per second. Large images are reduced and PNG encoding runs on a background thread. Hidden tabs clear their view and stop polling.
- If Mirror is waiting, choose Explore, bring the MacRes window forward or reduce its size. If it shows **Offline**, check the tunnel or proxy. If it shows **Locked**, copy a fresh link from the running MacRes window.
