
CoverageResult djk_make_CoverageResult(bool v_receiver, bool v_refreshed, bool v_near, uint v_shared_count, uint v_candidates, uint v_base_candidates, bool v_history_valid, bool v_history_blended, uint v_contributors) { CoverageResult r = (CoverageResult)0; r.receiver = v_receiver; r.refreshed = v_refreshed; r.near = v_near; r.shared_count = v_shared_count; r.candidates = v_candidates; r.base_candidates = v_base_candidates; r.history_valid = v_history_valid; r.history_blended = v_history_blended; r.contributors = v_contributors; return r; }

CoverageGroupStats djk_make_CoverageGroupStats(uint4 v_receivers, uint4 v_candidates, uint4 v_temporal) { CoverageGroupStats r = (CoverageGroupStats)0; r.receivers = v_receivers; r.candidates = v_candidates; r.temporal = v_temporal; return r; }
