-- Covering index for the per-view "is this a new session?" check in
-- update_content_analytics. Without it, every post view scanned all prior
-- events for that post, so page latency grew with traffic.
CREATE INDEX IF NOT EXISTS idx_events_content_session
    ON analytics_events(content_id, session_hash, timestamp);
