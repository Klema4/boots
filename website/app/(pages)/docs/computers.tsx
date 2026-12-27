import Link from "next/link";

export function ComputerGuide() {
  return (
    <>
      <p>Want a bot to test a Python script, check a web page or prepare a file? Give it a Linux computer. The Boots server handles chat. A machine you connect as the <strong>host</strong> runs the bots’ computers. You can use the same Linux machine for both if it has enough capacity.</p>
      <p>As an admin, open <strong>Settings → Computers</strong> in the <Link href="/docs/start/">paired desktop app</Link>. Connect one host for the server. Each private bot gets its own workspace when it first wakes up. Shared bots can’t use computers.</p>

      <h2>Choose where to run them</h2>
      <ul>
        <li><a href="#linux">Linux server with QEMU/KVM</a> gives each bot a virtual machine (VM) with its own Linux kernel. The VMs work offline.</li>
        <li><a href="#linux">Linux server with Docker</a> gives each bot a separate container. Containers share the host kernel. This option supports public HTTPS if you enable it.</li>
        <li><a href="#mac">Local VM on Apple silicon</a> runs one Debian VM on your Mac. Each bot has a separate Docker container inside it.</li>
      </ul>
      <p>Already connected? <a href="#test">Try a first task</a> or <a href="#desktop">open a desktop</a>.</p>

      <h2 id="linux">Connect a Linux server</h2>
      <p>Use a dedicated non-root Linux account with Python 3.11+ and curl. To build the worker image on the host, both options need Docker Engine 24+ with BuildKit, access to the Docker socket and cgroups v2 with CPU, memory and process limits. The host can run without a monitor.</p>
      <p><strong>For a VM per bot</strong>, use x86_64 Linux with access to <code>/dev/kvm</code> (KVM API 12), QEMU 7.2+ with seccomp and a working user systemd session with delegated cgroups v2. On a VPS, check whether your provider supports nested virtualization.</p>
      <p>Choose <strong>Linux server</strong>, select <strong>QEMU/KVM</strong> or <strong>Docker</strong> under <strong>Runtime</strong>, then use one of these connection methods.</p>

      <h3>Connect over SSH from macOS or Linux</h3>
      <p>First verify the host key and make sure you can sign in with an SSH key. Enter an SSH alias or <code>user@host</code> in <strong>SSH host or alias</strong> and select <strong>Connect server</strong>. Boots copies and checks the worker. Keep the desktop app open for this connection. Then <a href="#enable">check the host and enable computers</a>.</p>
      <p>Use your Boots server’s HTTPS address. For local development, Boots also supports <code>http://127.0.0.1:8080</code> with SSH forwarding to loopback port 18443 on the host. A plain HTTP address on your home network won’t work for setup.</p>

      <h3>Pair manually for an always-on host</h3>
      <p>Use this from Windows or when you want to close the desktop app. The Linux host must be able to reach your Boots server over HTTPS. On the host, open a trusted copy of the <a href="https://github.com/Klema4/boots">Boots repository</a> as the dedicated user. Select <strong>Pair manually</strong> in Boots and run this from the repository root on Linux.</p>
      <pre>python3 -I scripts/boots-setup.py</pre>
      <p>Verify the server address, enter its HTTPS origin, then enter the five-minute code at the hidden prompt. Keep this helper running. Continue to <a href="#enable">host checks</a>.</p>

      <h2 id="mac">Try a local VM on Apple silicon</h2>
      <p>Connect the desktop app to your Boots server over HTTPS or to <code>http://127.0.0.1:8080</code> for local development. Install Lima 2 or newer with Homebrew on your Mac.</p>
      <pre>brew install lima</pre>
      <p>Go to <strong>Settings → Computers → Local VM</strong>. Choose <strong>Create VM</strong> for a new <code>boots-lab</code>. Boots allocates 4 CPUs, 6 GiB of RAM and up to 30 GiB of disk for this host and sets up Debian with Docker. It shares no Mac folders.</p>
      <p>If the VM already exists, choose <strong>Start &amp; connect</strong> or <strong>Connect VM</strong>. Keep Boots open and the Mac awake.</p>

      <h2 id="enable">Check the host and enable computers</h2>
      <ol>
        <li>Confirm the hostname and review <strong>Host checks</strong>. Install any missing system packages on the host, then choose <strong>Retry checks</strong>.</li>
        <li>If the worker image or VM assets are missing, stop any running computers. Use <strong>Copy full plan</strong> to review the build and check its SHA-256 before choosing <strong>Approve &amp; build</strong> or <strong>Build &amp; enable</strong>. Wait for the checks to finish.</li>
        <li>In <strong>Resource limits</strong>, match the runtime to the host. Set CPU, RAM, the number of computers allowed to run at once and the idle timeout. Start with one computer if capacity is tight. Leave room for the host and an extra 256 MiB per QEMU guest. Choose <strong>Save limits</strong> if you made changes.</li>
        <li>Choose <strong>Enable computers</strong> if the build didn’t already enable them. Look for <strong>Connected</strong>. This makes the host available to private bot owners on your server.</li>
      </ol>

      <h2 id="test">Try a first task</h2>
      <p>Open a private bot you own. In the right sidebar choose <strong>Computer → Bot’s computer → Wake</strong>. A command in chat can also wake a sleeping computer. Choose a <Link href="/docs/models/">model that supports Boots tools</Link> and ask it to do a small offline test.</p>
      <blockquote>Use your computer to write “12 blue mugs” to /work/order.txt with Python. Read the file back and tell me what it says.</blockquote>
      <p>Check the tool result for <strong>12 blue mugs</strong>. Choose <strong>Stop</strong>, then <strong>Wake</strong> and ask the bot to read the file again. Files in <code>/work</code> survive a normal stop. Open windows, the desktop and the home folder reset. A second private bot has a separate <code>/work</code> folder.</p>

      <h2 id="desktop">Watch the desktop or take control</h2>
      <p>In <strong>Settings → Computers → Display mode</strong>, choose when the graphical desktop starts. Stop and wake a running computer to apply the change.</p>
      <ul>
        <li><strong>On demand</strong> is the default. Choose <strong>Open desktop</strong> after waking the bot to start Xfce. Do this before asking the bot to look at the screen.</li>
        <li><strong>Desktop</strong> starts Xfce every time the computer wakes.</li>
        <li><strong>Headless</strong> runs terminal commands and Python without a screen.</li>
      </ul>
      <p>With a model that supports images and tools, try “Open Files and find order.txt in Workspace.” The model can use screenshots, click, type, scroll and drag. It can see the screen and command output, so keep secrets out of both.</p>
      <p>Select <strong>Take control</strong> to use your own mouse and keyboard. New bot actions pause. A command already in progress may finish. Press Escape or choose <strong>Release control</strong> to watch again. Close the viewer to let the idle timer put the computer to sleep.</p>

      <h2 id="web">Allow web access on Docker</h2>
      <p>Computers start <strong>Offline</strong>. Local files and Python work offline. To allow browsing on Docker, stop all bot computers, check <strong>Host checks → Chromium sandbox</strong>, then choose <strong>Web access → Public HTTPS</strong> in Computers settings.</p>
      <p>This applies to Chromium and terminal commands for <strong>all private bots</strong> on the server. Only public HTTPS destinations on port 443 are available. Use test accounts. Leave web access off if the bot only needs a <Link href="/docs/connectors/">connected app</Link>.</p>

      <h2>When something doesn’t work</h2>
      <p><strong>Host disconnected?</strong> After restarting the helper or Boots server, pair again with the same Linux account, server address and runtime. Keep <code>~/.local/state/boots-computer</code> intact. Before switching hosts, stop all computers and choose <strong>Disconnect</strong>.</p>
      <p><strong>Wake fails?</strong> Refresh the host status. Check available capacity and make sure the worker’s CPU, RAM and workspace requirements fit the saved limits. For KVM, check the host’s virtualization support and verified VM assets.</p>
      <p><strong>Chat answers without running the task?</strong> Check that the bot is private, tools are enabled for the model and you’ve released control. Try one short command. A command has 12 seconds to finish and the model receives up to 8 KiB of output.</p>
    </>
  );
}
