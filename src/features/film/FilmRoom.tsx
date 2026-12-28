import { useState } from "react";
import { canonicalWatchUrl, parseYouTubeAddress } from "./youtubeUrl";
import { Button } from "../../ui/Button";

/**
 * Minimal Film Room player. The iframe exists only while this component is mounted, so leaving
 * the view releases the player. Embedding depends on the video owner's settings and on the network;
 * when it fails the user still has the canonical address and manual timestamps.
 *
 * Not yet verified in the packaged Windows app. See docs/research/youtube-spike.md.
 */
export function FilmRoom() {
  const [address, setAddress] = useState("");
  const [parsed, setParsed] = useState<ReturnType<typeof parseYouTubeAddress>>(null);
  const [checked, setChecked] = useState(false);

  const submit = () => {
    setParsed(parseYouTubeAddress(address));
    setChecked(true);
  };

  return (
    <section aria-label="Film Room" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 880 }}>
      <h1 style={{ fontSize: 18, margin: 0 }}>Film Room</h1>
      <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <span>Video address (YouTube watch, youtu.be, live or embed link)</span>
        <input
          value={address}
          onChange={(e) => setAddress(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && submit()}
          style={{ font: "inherit", padding: 6, background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 }}
        />
      </label>
      <div>
        <Button variant="primary" onClick={submit}>Load video</Button>
      </div>
      {checked && !parsed && (
        <p role="alert" style={{ color: "#ff8a80" }}>
          That is not a supported YouTube address. Check that it starts with https://www.youtube.com or https://youtu.be.
        </p>
      )}
      {parsed && (
        <>
          <iframe
            title="Film Room video"
            src={`https://www.youtube.com/embed/${parsed.videoId}${parsed.startSeconds ? `?start=${parsed.startSeconds}` : ""}`}
            width={640}
            height={360}
            referrerPolicy="strict-origin-when-cross-origin"
            allow="accelerometer; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
            style={{ border: 0, maxWidth: "100%" }}
          />
          <p style={{ color: "#a0a7b4", fontSize: 12 }}>
            If the video does not appear, use the canonical address and enter timestamps by hand:{" "}
            <code>{canonicalWatchUrl(parsed.videoId, parsed.startSeconds)}</code>
          </p>
        </>
      )}
    </section>
  );
}
