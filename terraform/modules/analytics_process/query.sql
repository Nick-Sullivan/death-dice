-- Note, due to DISTINCT these aggregations are not correct for players without accounts

WITH 
  -- One row per write. A retried Extract or Transform can store the same write twice; copies share
  -- the game, version, timestamp (to the microsecond) and event type, which no two writes do.
  -- date_id is in the partition so the date filter below still reads only that day's files.
  game_unique AS (
    SELECT * FROM (
      SELECT
        game.*,
        ROW_NUMBER() OVER (
          PARTITION BY date_id, id, version, modified_at, meta_event_type
        ) AS copy_number
      FROM
        game
    )
    WHERE copy_number = 1
  ),
  game_per_player AS (
    SELECT 
      game_unique.*,
      player
    FROM 
      game_unique
      CROSS JOIN UNNEST(players) AS t(player)
  ),
  game_per_spectator AS (
    SELECT 
      game_unique.*,
      spectator
    FROM 
      game_unique
      CROSS JOIN UNNEST(spectators) AS t(spectator)
  ),
  games_played AS (
    SELECT 
      date_id,
      player.account_id AS account_id,
      'games_played' AS metric,
      COUNT( DISTINCT id ) AS count
    FROM 
      game_per_player
    WHERE 
      player.finished
      AND player.outcome != ''  --Just joined
    GROUP BY 
      date_id,
      player.account_id
  ),
  dice_rolled AS (
    SELECT 
      date_id,
      player.account_id AS account_id,
      'dice_rolled' as metric,
      COUNT(*) AS count
    FROM 
      game_per_player
    WHERE 
      meta_event_type = 'MODIFY'
      AND modified_action = 'ROLL_DICE'
      AND player.id = modified_by
    GROUP BY 
      date_id,
      player.account_id
  ),
  round_outcomes AS (
    SELECT
      date_id,
      player.account_id AS account_id,
      CONCAT('outcome_', LOWER(player.outcome)) AS metric,
      -- round_id restarts in every game, so count (game, round) pairs
      COUNT( DISTINCT CONCAT(id, '#', CAST(round_id AS varchar)) ) AS count
    FROM
      game_per_player
    WHERE
      player.finished = true
      AND player.outcome != ''  --Just joined
    GROUP BY
      date_id,
      player.account_id,
      player.outcome
  ),
  rounds_played AS (
    SELECT
      date_id,
      account_id,
      'rounds_played' AS metric,
      SUM(round_outcomes.count) AS count
    FROM
      round_outcomes
    GROUP BY
      date_id,
      account_id
  ),
  rounds_spectated AS (
    SELECT
      date_id,
      spectator.account_id AS account_id,
      'rounds_spectated' AS metric,
      COUNT(DISTINCT CONCAT(id, '#', CAST(round_id AS varchar))) AS count
    FROM
      game_per_spectator
    GROUP BY
      date_id,
      spectator.account_id
  ),
  all_stats AS (
    SELECT * FROM games_played
    UNION ALL SELECT * FROM dice_rolled
    UNION ALL SELECT * FROM round_outcomes
    UNION ALL SELECT * FROM rounds_played
    UNION ALL SELECT * FROM rounds_spectated
  )

SELECT 
  * 
FROM 
  all_stats
WHERE 
  date_id = ?
  AND account_id IS NOT NULL
