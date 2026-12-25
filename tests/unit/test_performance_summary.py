"""Weighted averages, interrupted sessions, and absent/truncated evidence."""
import importlib.util
import unittest
from pathlib import Path
spec = importlib.util.spec_from_file_location("performance_summary", Path(__file__).resolve().parents[2]/"scripts/summarize_performance.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
class PerformanceSummaryTests(unittest.TestCase):
    def test_texture_and_replay_costs_keep_their_scene_and_phase(self):
        report = module.summarize([
            'RBO_METRIC texture_services scene=tavern phase=presentation_gap creates=2 locks=0 unlocks=0 create_ms=2 lock_ms=0 unlock_ms=0',
            'RBO_METRIC init_breakdown from=view_ranking to=ranking_replay total_ms=20 file_services_ms=2 graphics_services_ms=13 audio_services_ms=0 other_services_ms=1 outside_services_ms=4 interrupted=false',
            'RBO_METRIC gameplay_area stage=1 area=4 frames=598 updates=1111 measured_ms=10002 max_present_gap_ms=27 low_1pct_avg_fps=46 low_1pct_avg_aps=47 reason=interval',
            'RBO_METRIC gameplay_area stage=1 area=4 frames=2 updates=1 measured_ms=40 max_present_gap_ms=25 low_1pct_avg_fps=40 low_1pct_avg_aps=0 reason=scene_end',
        ])
        self.assertEqual(report['texture_services'][0]['phase'], 'presentation_gap')
        self.assertEqual(report['initialization_samples'][0]['to_scene'], 'ranking_replay')
        self.assertEqual(report['worst_full_windows_by_area'][0]['low_1pct_avg_aps'], 47)
        self.assertEqual(report['invalid_records'], 0)

    def test_one_percent_lows_keep_full_session_tails_and_do_not_average_window_lows(self):
        report=module.summarize([
            'RBO_METRIC fps scene=gameplay_or_demonstration intervals=600 measured_ms=10000 low_1pct_avg_fps=2',
            'RBO_METRIC fps_summary scene=all intervals=600 measured_ms=10000 low_1pct_avg_fps=35.5',
            'RBO_METRIC logic_summary scene=all updates=1200 measured_ms=10000 low_1pct_avg_aps=65.25',
            'RBO_METRIC gameplay_area_summary stage=6 area=4 frames=600 updates=1200 measured_ms=10000 max_present_gap_ms=50 low_1pct_avg_fps=35.5 low_1pct_avg_aps=65.25',
        ])
        self.assertEqual(report['low_1pct_avg'],dict(fps={'all':35.5},aps={'all':65.25}))
        self.assertEqual(report['fps_overall']['low_1pct_avg_fps'],35.5)
        self.assertEqual(report['gameplay_by_stage_area'][0]['low_1pct_avg_aps'],65.25)
        old=module.summarize(['RBO_METRIC fps_summary scene=all intervals=600 measured_ms=10000'])
        self.assertEqual(old['low_1pct_avg'],dict(fps={},aps={}))
        self.assertNotIn('low_1pct_avg_fps',old['fps_overall'])
    def test_stage_six_area_four_uses_weighted_intervals_and_summary_without_double_counting(self):
        report = module.summarize([
            'RBO_METRIC gameplay_area stage=6 area=4 frames=60 updates=120 measured_ms=1000 max_present_gap_ms=17',
            'RBO_METRIC gameplay_area stage=6 area=4 frames=40 updates=80 measured_ms=2000 max_present_gap_ms=80',
            'RBO_METRIC gameplay_area_summary stage=6 area=4 frames=100 updates=200 measured_ms=3000 max_present_gap_ms=80',
            'RBO_METRIC gameplay_area stage=6 area=3 frames=60 updates=118 measured_ms=1000 max_present_gap_ms=20',
            'RBO_METRIC gameplay_area stage=99 area=4 frames=1 updates=120 measured_ms=1 max_present_gap_ms=1',
        ])
        areas = report['gameplay_by_stage_area']
        self.assertEqual([(a['stage'],a['area']) for a in areas], [(6,3),(6,4)])
        self.assertAlmostEqual(areas[1]['average_updates_per_second'], 200/3)
        self.assertEqual(areas[1]['frames'], 100)
        self.assertEqual(areas[1]['max_present_gap_ms'], 80)
        self.assertEqual(report['invalid_records'], 1)
        self.assertIsNone(report['logic_updates'])
    def test_weighted_rates_loads_and_separate_transitions(self):
        report = module.summarize([
            "RBO_METRIC fps scene=tavern window_fps=60 mean_fps=60 intervals=60 measured_ms=1000 reason=interval",
            "RBO_METRIC fps scene=tavern window_fps=15 mean_fps=30 intervals=30 measured_ms=2000 reason=scene_end",
            "RBO_METRIC fps_summary scene=tavern mean_fps=30 intervals=90 measured_ms=3000",
            "RBO_METRIC fps_summary scene=all mean_fps=30 intervals=90 measured_ms=3000",
            "RBO_METRIC load from=title to=tavern elapsed_ms=6000 initialization_ms=4000 samples=1",
            "RBO_METRIC load from=title to=tavern elapsed_ms=4000 initialization_ms=2000 samples=2",
            "RBO_METRIC load from=tavern to=stage_select elapsed_ms=2000 initialization_ms=1000 samples=1",
            "RBO_METRIC load_incomplete from=stage_select to=gameplay reason=closed counted_in_mean=false",
            "RBO_METRIC load_excluded from=title to=tavern reason=movie_or_minimized",
        ])
        self.assertEqual(report['fps_overall']['average_fps'],30)
        self.assertEqual(report['fps_by_scene']['tavern']['presentation_intervals'],90)
        self.assertEqual(report['completed_loads'],3)
        self.assertEqual(report['average_load_seconds'],4)
        self.assertEqual(report['loads'][1]['average_seconds'],5)
        self.assertEqual(report['loads'][1]['average_initialization_seconds'],3)
        self.assertEqual(report['incomplete_loads'],1)
        self.assertEqual(report['excluded_loads'],1)
        self.assertTrue(report['session_summary_present'])
    def test_crash_uses_flushed_windows_without_inventing_unlogged_time(self):
        report=module.summarize(['unrelated error', 'RBO_METRIC fps scene=gameplay_or_demonstration intervals=400 measured_ms=10000', 'RBO_METRIC fps scene=gameplay_or_demonstration intervals=', 'RBO_METRIC load from=title to=tavern elapsed_ms=nan initialization_ms=1'])
        self.assertEqual(report['fps_overall']['average_fps'],40)
        self.assertFalse(report['session_summary_present'])
        self.assertEqual(report['invalid_records'],2)
        self.assertIsNone(report['average_load_seconds'])
    def test_logic_summary_uses_observed_updates_and_elapsed_time(self):
        report=module.summarize(['RBO_METRIC logic updates=900 measured_ms=10000','RBO_METRIC logic_summary updates=2100 measured_ms=20000'])
        self.assertEqual(report['logic_updates']['average_updates_per_second'],105)
        self.assertEqual(report['logic_updates']['updates'],2100)
    def test_older_logs_have_no_measurements_not_zero_fps(self):
        report=module.summarize(['RBO_PROFILE Vulkan CPU encode+submit: total_ms=100'])
        self.assertFalse(report['measurements_available'])
        self.assertIsNone(report['fps_overall'])
        self.assertEqual(report['loads'],[])
    def test_logic_scenes_and_stutter_records_survive_missing_final_summary(self):
        report=module.summarize(['RBO_METRIC logic scene=title updates=120 measured_ms=1000','RBO_METRIC logic scene=tavern updates=180 measured_ms=2000','RBO_METRIC stutter scene=tavern gap_ms=250 threshold_ms=100 count=1 max_gap_ms=250 session_ms=5000 kind=presentation_gap','RBO_METRIC stutter scene=tavern gap_ms=1500 threshold_ms=100 count=2 max_gap_ms=1500 session_ms=9000 kind=presentation_gap'])
        self.assertEqual(report['logic_updates_by_scene']['title']['average_updates_per_second'],120)
        self.assertEqual(report['logic_updates_by_scene']['tavern']['average_updates_per_second'],90)
        self.assertEqual(report['logic_updates']['average_updates_per_second'],100)
        self.assertEqual(report['stutters_by_scene']['tavern'],dict(count=2,total_gap_ms=1750,max_gap_ms=1500))
    def test_final_scene_summaries_replace_partial_windows_without_double_counting(self):
        report=module.summarize(['RBO_METRIC logic scene=title updates=120 measured_ms=1000','RBO_METRIC logic_summary scene=title updates=240 measured_ms=2000','RBO_METRIC logic_summary scene=tavern updates=180 measured_ms=2000','RBO_METRIC logic_summary scene=all updates=420 measured_ms=4000','RBO_METRIC stutter scene=tavern gap_ms=250 threshold_ms=100 count=1 max_gap_ms=250','RBO_METRIC stutter_summary scene=tavern count=2 total_gap_ms=1750 max_gap_ms=1500 threshold_ms=100'])
        self.assertEqual(report['logic_updates']['average_updates_per_second'],105)
        self.assertEqual(report['logic_updates_by_scene']['title']['updates'],240)
        self.assertEqual(report['stutters_by_scene']['tavern']['count'],2)
    def test_online_pacing_presentation_and_peer_statistics_are_independent(self):
        report = module.summarize([
            "RBO_ONLINE started players=2 simulation_hz=120 fps_cap=none",
            "RBO_ONLINE pacing frame=120 ticks=120 confirmed=118 interval_aps=120.0 speed_ratio=1.0",
            "RBO_ONLINE presentation frame=120 presented=340 unique_presented=119 repeated_presented=221 fps=340.0",
            "RBO_ONLINE rollback frame=120 restores=2 replayed_updates=4",
            "RBO_ONLINE network frame=120 peer_slot=2 ping_ms=23 rtt_jitter_ms=2.0 send_queue=0",
            "RBO_ONLINE network frame=240 peer_slot=2 ping_ms=31 rtt_jitter_ms=2.4 send_queue=3",
            "RBO_ONLINE summary ticks=240 aps=120.0 fps=340.0",
        ])["online"]
        self.assertEqual(report["summary"]["ticks"], 240)
        self.assertEqual(report["presentation"][0]["unique_presented"], 119)
        self.assertEqual(report["rollback"][0]["replayed_updates"], 4)
        self.assertEqual(report["peer_summary"][0]["ping_mean_ms"], 27)
        self.assertEqual(report["peer_summary"][0]["max_send_queue"], 3)
        solo = module.summarize(["RBO_ONLINE network frame=120 mode=solo ping_ms=na rtt_jitter_ms=na peers=0"])["online"]
        self.assertIsNone(solo["network"][0]["ping_ms"])
        self.assertEqual(solo["peer_summary"], [])
        old = module.summarize(["RBO_ONLINE ticks=3001 confirmed=3001 pending=0 recovered=721 aps=119.98"])["online"]
        self.assertEqual(old["last_pacing"]["ticks"], 3001)
if __name__=='__main__':unittest.main()
