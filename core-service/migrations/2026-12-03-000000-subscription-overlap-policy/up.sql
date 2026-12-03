-- 新訂閱的版本遇到其他訂閱已有的集數時怎麼處理（一集只留一個版本）
ALTER TABLE subscriptions
  ADD COLUMN overlap_policy VARCHAR(20) NOT NULL DEFAULT 'first_started'
    CHECK (overlap_policy IN ('first_started', 'replace', 'ask'));
