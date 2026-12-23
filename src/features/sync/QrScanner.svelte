<!--
  Camera preview that reads the pairing QR code on the phone. Everything runs
  in the web view (getUserMedia + jsQR): frames are never stored or sent. The
  camera stops when a code is read, on «Dejar de escanear», when the app goes
  to the background and when this component goes away.
-->
<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import { cameraProblem, frameSize, SCAN_EVERY_MS, type CameraProblem } from "./qr";

  interface Props {
    /** Called once with the text of the first QR code read. */
    onresult: (text: string) => void;
    /** Called when scanning ends without a code (`null`: the user stopped it). */
    onstop: (problem: CameraProblem | null) => void;
  }

  let { onresult, onstop }: Props = $props();

  const t = es.sync.scan;
  let video: HTMLVideoElement | undefined = $state();
  let ready = $state(false);

  $effect(() => {
    if (!video) return;
    const element: HTMLVideoElement = video;
    let stream: MediaStream | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let done = false;
    const canvas = document.createElement("canvas");

    function finish(): void {
      done = true;
      clearTimeout(timer);
      stream?.getTracks().forEach((track) => track.stop());
      stream = null;
      element.srcObject = null;
      document.removeEventListener("visibilitychange", hidden);
    }

    function hidden(): void {
      if (!document.hidden || done) return;
      finish();
      onstop(null);
    }

    async function start(): Promise<void> {
      try {
        const [decoder, media] = await Promise.all([
          import("jsqr"),
          navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" }, audio: false }),
        ]);
        if (done) {
          media.getTracks().forEach((track) => track.stop());
          return;
        }
        stream = media;
        element.srcObject = media;
        await element.play();
        ready = true;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        const read = (): void => {
          if (done) return;
          if (context && element.videoWidth > 0) {
            const size = frameSize(element.videoWidth, element.videoHeight);
            canvas.width = size.width;
            canvas.height = size.height;
            context.drawImage(element, 0, 0, size.width, size.height);
            const frame = context.getImageData(0, 0, size.width, size.height);
            const code = decoder.default(frame.data, size.width, size.height, { inversionAttempts: "attemptBoth" });
            if (code?.data) {
              finish();
              onresult(code.data);
              return;
            }
          }
          timer = setTimeout(read, SCAN_EVERY_MS);
        };
        read();
      } catch (error) {
        if (done) return;
        finish();
        onstop(cameraProblem(error));
      }
    }

    document.addEventListener("visibilitychange", hidden);
    void start();
    return finish;
  });
</script>

<div class="scanner">
  <p role="status">{ready ? t.aim : t.opening}</p>
  <!-- The live picture only helps to aim; the text above says what to do. -->
  <video bind:this={video} muted playsinline aria-hidden="true"></video>
  <Button data-pair="stop-scan" onclick={() => onstop(null)}>{t.stop}</Button>
</div>

<style>
  .scanner {
    display: grid;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }
  video {
    width: 100%;
    max-height: 50vh;
    object-fit: cover;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: #000;
  }
</style>
