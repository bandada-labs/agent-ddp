# ddp up action

Boots an Android emulator of ddp's own on a Linux runner in the background while the job builds, from ddp_base and
the system image kept in the Actions cache. Call it twice:

```yaml
- uses: bandada-labs/agent-ddp/actions/up@<tag>
  with:
    mode: start
    up-args: --wait-network
- run: ./gradlew assembleDebug assembleDebugAndroidTest
- uses: bandada-labs/agent-ddp/actions/up@<tag>
  with:
    mode: join
- run: ddp test --app com.example   # DDP_DEVICE names the emulator
```

`start` makes `/dev/kvm` usable, restores the cache (key: runner image, ddp version, API level, CPU, `cache-key`),
installs only what is missing (the google_apis image, the emulator, adb; an installed package is never upgraded, since a newer emulator
refuses the snapshots an older one saved) and runs `ddp up --platform android --background --image <api>`. `join`
runs `ddp up --join`, so the step fails with the up's own reason, and saves the cache after the first boot.
A hosted runner has no graphics card: pass `--gpu software` in `up-args`, or let the emulator choose.

`test.sh` runs `start.sh` on a fake SDK in a temp folder, with no real SDK touched and nothing booted.
