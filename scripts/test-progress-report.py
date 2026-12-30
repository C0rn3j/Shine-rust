#!/usr/bin/env python3
import copy
import csv
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

root = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("progress_report", root / "scripts/progress-report.py")
report = importlib.util.module_from_spec(spec)
spec.loader.exec_module(report)


def reject_duplicate_keys(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


class ManifestFormatTests(unittest.TestCase):
    def test_duplicate_key_detection_including_nested_objects(self):
        for text in ('{"key": 1, "key": 2}', '{"outer": {"key": 1, "key": 2}}'):
            with self.subTest(text=text), self.assertRaisesRegex(ValueError, "duplicate JSON key: key"):
                json.loads(text, object_pairs_hook=reject_duplicate_keys)

    def test_manifests_have_unique_keys_and_sorted_rvas(self):
        for name in ("shineeng.json", "opengl.json", "d3d8.json", "shinemap_v50.json", "shinemap_v51.json", "shineradiant.json"):
            with self.subTest(manifest=name):
                manifest = json.loads((root / "progress" / name).read_text(encoding="utf-8"),
                                      object_pairs_hook=reject_duplicate_keys)
                rvas = list(manifest["functions"])
                self.assertEqual(rvas, sorted(rvas, key=lambda rva: int(rva, 16)))


class ProgressTests(unittest.TestCase):
    def setUp(self):
        self.manifest = report.load(root / "progress/shineeng.json")
        self.inventory = {
            "schema": 1,
            "program": {"name": "ShineEng.dll", "sha256": self.manifest["sha256"]},
            "functions": [{"rva": key, "address": key, "name": key}
                          for key in self.manifest["functions"]] +
                         [{"rva": "123", "address": "123", "name": "unknown"}],
            "structs": [{"path": "/test/example", "fields": []}],
        }

    def test_seed_and_unknown(self):
        output = report.generate(self.inventory, self.manifest, root.parent / "Bin/ShineEng.dll")
        self.assertEqual(len(output["functions"]), len(self.manifest["functions"]) + 1)
        self.assertEqual(output["functions"][-1]["progress"]["implementation"], "unknown")
        self.assertEqual(output["structs"][0]["progress"]["status"], "unknown")

    def test_wrong_hash(self):
        self.inventory["program"]["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "hashes differ"):
            report.generate(self.inventory, self.manifest, None)

    def test_missing_function(self):
        self.inventory["functions"].pop(0)
        with self.assertRaisesRegex(ValueError, "missing from Ghidra"):
            report.generate(self.inventory, self.manifest, None)

    def test_duplicate_rva(self):
        self.inventory["functions"].append(copy.copy(self.inventory["functions"][0]))
        with self.assertRaisesRegex(ValueError, "duplicate inventory RVA"):
            report.generate(self.inventory, self.manifest, None)

    def test_invalid_source(self):
        self.manifest["functions"]["0x260f0"]["rust"] = ["src/win32_bridge/mod.rs::not_a_function"]
        with self.assertRaisesRegex(ValueError, "symbol not found"):
            report.generate(self.inventory, self.manifest, None)

    def test_bypass_not_full_replacement(self):
        entry = self.manifest["functions"]["0x13d370"]
        entry["deployment"] = "fully_replaced"
        with self.assertRaisesRegex(ValueError, "requires fully implemented"):
            report.generate(self.inventory, self.manifest, None)

    def test_vtable_slots_require_rvas(self):
        entry = self.manifest["functions"]["0x12da20"]
        for slots in ([], ["-1"], ["not-a-slot"], ["0xABCD"]):
            entry["vtable_slots"] = slots
            with self.assertRaisesRegex(ValueError, "vtable"):
                report.generate(self.inventory, self.manifest, None)

    def test_selects_manifests_by_hash(self):
        self.assertEqual(report.select_manifest(self.inventory).name, "shineeng.json")
        renderer = report.load(root / "progress/opengl.json")
        self.inventory["program"]["sha256"] = renderer["sha256"]
        self.assertEqual(report.select_manifest(self.inventory).name, "opengl.json")
        d3d8 = report.load(root / "progress/d3d8.json")
        self.inventory["program"]["sha256"] = d3d8["sha256"]
        self.assertEqual(report.select_manifest(self.inventory).name, "d3d8.json")
        compiler = report.load(root / "progress/shinemap_v50.json")
        self.inventory["program"]["sha256"] = compiler["sha256"]
        self.assertEqual(report.select_manifest(self.inventory).name, "shinemap_v50.json")
        compiler_v51 = report.load(root / "progress/shinemap_v51.json")
        self.inventory["program"]["sha256"] = compiler_v51["sha256"]
        self.assertEqual(report.select_manifest(self.inventory).name, "shinemap_v51.json")
        editor = report.load(root / "progress/shineradiant.json")
        self.inventory["program"]["sha256"] = editor["sha256"]
        self.assertEqual(report.select_manifest(self.inventory).name, "shineradiant.json")
        self.inventory["program"]["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "exactly one manifest"):
            report.select_manifest(self.inventory)

    def test_renderer_manifest_and_cli(self):
        renderer = report.load(root / "progress/opengl.json")
        inventory = {
            "schema": 1,
            "program": {"name": "RendOGL.dll", "sha256": renderer["sha256"]},
            "functions": [{"rva": "7b610", "address": "2007b610", "name": "renderer_init"},
                          {"rva": "1000", "address": "20001000", "name": "unknown"},
                          {"rva": "44f90", "address": "20044f90", "name": "load_fonts"},
                          {"rva": "45990", "address": "20045990", "name": "draw_formatted_text"},
                          {"rva": "48f00", "address": "20048f00", "name": "IsBoundsOutsideViewFrustum"},
                          {"rva": "295c0", "address": "200295c0", "name": "append_2d_fan"},
                          {"rva": "2ba80", "address": "2002ba80", "name": "EmitLightFlareInstance"},
                          {"rva": "76e10", "address": "20076e10", "name": "ComputeDepthOccludedSpriteColor"},
                          {"rva": "49d80", "address": "20049d80", "name": "get_initialized"},
                          {"rva": "58d90", "address": "20058d90", "name": "get_factory_value"},
                          {"rva": "580b0", "address": "200580b0", "name": "load_texture_index"},
                          {"rva": "582e0", "address": "200582e0", "name": "LoadAndDrawTextureQuadByName"},
                          {"rva": "56b90", "address": "20056b90", "name": "DrawViewEnvironmentalOverlay"},
                          {"rva": "57d00", "address": "20057d00", "name": "DrawBoundTextureQuad2D"},
                          {"rva": "7e450", "address": "2007e450", "name": "load_texture_source"},
                          {"rva": "49e50", "address": "20049e50", "name": "find_effector"},
                          {"rva": "49ea0", "address": "20049ea0", "name": "delete_effector"},
                          {"rva": "4b640", "address": "2004b640", "name": "reset_render_queue"},
                          {"rva": "4b7f0", "address": "2004b7f0", "name": "queue_partial_effect_quad"},
                          {"rva": "4bb30", "address": "2004bb30", "name": "sort_and_render_queued_effectors"},
                          {"rva": "4bce0", "address": "2004bce0", "name": "queue_partial_effector_quad_by_index"},
                          {"rva": "7d0c0", "address": "2007d0c0", "name": "extract_channel"},
                          {"rva": "7d6a0", "address": "2007d6a0", "name": "CreateOrUpdateTextureFromPixels"},
                          {"rva": "7d1d0", "address": "2007d1d0", "name": "round_dimension"},
                          {"rva": "10490", "address": "20010490", "name": "convert_lightmaps"},
                          {"rva": "10890", "address": "20010890", "name": "load_light_styles"},
                          {"rva": "10c90", "address": "20010c90", "name": "allocate_lightmap_atlas"},
                          {"rva": "1ac40", "address": "2001ac40", "name": "UpdateAndQueueSmdModel"},
                          {"rva": "1b430", "address": "2001b430", "name": "StartSmdAnimationActionWithFrameRanges"},
                          {"rva": "1b560", "address": "2001b560", "name": "UpdateSmdActionsWithEventTiming"},
                          {"rva": "1b5d0", "address": "2001b5d0", "name": "UpdateSmdActionsWithoutEventTimingWrite"},
                          {"rva": "1b640", "address": "2001b640", "name": "ClearSmdActionSlotsByMask"},
                          {"rva": "1b8c0", "address": "2001b8c0", "name": "LookupSmdNamedBoneAliasIndex"},
                          {"rva": "1c380", "address": "2001c380", "name": "GetSmdBoneGroupIndex"},
                          {"rva": "1f2f0", "address": "2001f2f0", "name": "UpdateSmdAnimationActionSlots"},
                          {"rva": "1ddf0", "address": "2001ddf0", "name": "BlendSmdBoneKeyFrames"},
                          {"rva": "1fd00", "address": "2001fd00", "name": "SaveSmdActionSlotState"},
                          {"rva": "12600", "address": "20012600", "name": "resolve_bsp_materials"},
                          {"rva": "42c70", "address": "20042c70", "name": "ComputeDirectionalVertexColor"},
                          {"rva": "430e0", "address": "200430e0", "name": "GenerateVertDecayAlpha"},
                          {"rva": "70250", "address": "20070250", "name": "DrawSkyAndCloudLayers"},
                          {"rva": "32d10", "address": "20032d10", "name": "SubdividePatchCollisionGridRows"},
                          {"rva": "27be0", "address": "20027be0", "name": "ClipTraceIntervalAgainstPlane"},
                          {"rva": "35260", "address": "20035260", "name": "TracePatchCollisionFacets"},
                          {"rva": "35520", "address": "20035520", "name": "TestBoxAgainstPatchCollision"},
                          {"rva": "35f70", "address": "20035f70", "name": "ResizeFourChannelImageWithIPL"},
                          {"rva": "432f0", "address": "200432f0", "name": "DeformVerticesAlongNormalsWave"},
                          {"rva": "1a80", "address": "20001a80", "name": "RotateVectorAroundAxis"},
                          {"rva": "34a0", "address": "200034a0", "name": "UpdateTextureProcedureTime"},
                          {"rva": "7fb0", "address": "20007fb0", "name": "OGLSparksProcedure::DrawRandomizedSparkLine"},
                          {"rva": "f870", "address": "2000f870", "name": "LoadBspFogVolumes"},
                          {"rva": "fca0", "address": "2000fca0", "name": "OGLBspModel::LoadBspLightGrid"},
                          {"rva": "10150", "address": "20010150", "name": "LoadBspTextureInfo"},
                          {"rva": "10d30", "address": "20010d30", "name": "LoadBspSurfaces"},
                          {"rva": "15840", "address": "20015840", "name": "rendogl_15840"},
                          {"rva": "17820", "address": "20017820", "name": "rendogl_17820"},
                          {"rva": "194f0", "address": "200194f0", "name": "rendogl_194f0"},
                          {"rva": "75f80", "address": "20075f80", "name": "OpenGLDrawBumpPassGeometry"},
                          {"rva": "73ce0", "address": "20073ce0", "name": "EndEffectorRenderBuffersWithHardwarePasses"},
                          {"rva": "74260", "address": "20074260", "name": "EndEffectorRenderBuffers"},
                          {"rva": "75580", "address": "20075580", "name": "OpenGLRenderBumpMappedSurface"},
                          {"rva": "4a040", "address": "2004a040", "name": "GenerateAndModifyLayerTexcoords"},
                          {"rva": "4c490", "address": "2004c490", "name": "AdvanceAndBindAnimatedTextureLayer"},
                          {"rva": "4c860", "address": "2004c860", "name": "SortRenderKeyPointerPairs"},
                          {"rva": "6ea10", "address": "2006ea10", "name": "OpenGLConfigureBumpCombinerPass"},
                          {"rva": "2d380", "address": "2002d380", "name": "ApplyParticleMovementStages"},
                          {"rva": "2d4a0", "address": "2002d4a0", "name": "OGLParticleSpray::SpawnParticleFromPool"},
                          {"rva": "2e860", "address": "2002e860", "name": "ParseParticleWaveMovement"},
                          {"rva": "2e910", "address": "2002e910", "name": "ParseParticleWhirlMovement"},
                          {"rva": "2e9c0", "address": "2002e9c0", "name": "ParseParticleSqueezeMovement"},
                          {"rva": "2ea70", "address": "2002ea70", "name": "ParseParticleMovementStage"},
                          {"rva": "2ee60", "address": "2002ee60", "name": "ParseParticleStageParameters"},
                          {"rva": "371c0", "address": "200371c0", "name": "FinalizeEffectorRenderLayers"},
                          {"rva": "3ced0", "address": "2003ced0", "name": "EffectorCompileLayer"},
                          {"rva": "43bc0", "address": "20043bc0", "name": "ComputeEnvironmentMapTexcoords"},
                          {"rva": "43de0", "address": "20043de0", "name": "ComputeSphereMapEntityAxisTexcoords"},
                          {"rva": "43fe0", "address": "20043fe0", "name": "ScrollVertexTexcoords"},
                          {"rva": "44670", "address": "20044670", "name": "GenerateFogVertexTexcoords"},
                          {"rva": "460b0", "address": "200460b0", "name": "QueueLightmapIfStylesChanged"},
                          {"rva": "56660", "address": "20056660", "name": "SetPerspectiveProjectionAndViewport"},
                          {"rva": "5f9a0", "address": "2005f9a0", "name": "CLightOGL::CLightOGL_mfUploadBlock"},
                          {"rva": "5fbe0", "address": "2005fbe0", "name": "UpdateLightmapTextureStyles"},
                          {"rva": "73200", "address": "20073200", "name": "OGLRenderer::RenderDynamicLightPassesForCurrentMesh"},
                          {"rva": "6fbc0", "address": "2006fbc0", "name": "BeginEffectorRenderBuffersWithLightmap"}],
            "structs": [],
        }
        result = report.generate(inventory, renderer, root.parent / "Bin/RendOGL.dll")
        self.assertEqual(result["functions"][0]["progress"]["verification"], "unverified")
        self.assertEqual(result["functions"][1]["progress"]["implementation"], "unknown")
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "inventory.json"
            output = Path(directory) / "report.json"
            path.write_text(json.dumps(inventory), encoding="utf-8")
            run = subprocess.run([sys.executable, str(root / "scripts/progress-report.py"),
                                  str(path), "--json", str(output)],
                                 capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertEqual(json.loads(output.read_text())["functions"][0]["progress"]["switch"],
                             "SHINE_FIX_GL_EXTENSIONS")

    def test_ambiguous_manifest_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            duplicate = Path(directory) / "duplicate.json"
            duplicate.write_text(json.dumps(self.manifest), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "found 2"):
                report.select_manifest(self.inventory, [root / "progress/shineeng.json", duplicate])

    def test_structs_csv_and_json(self):
        comment = 'A comment, with "quotes"\r\nand a \\n literal'
        self.inventory["functions"][0].update(comment=comment, entry_pre_comment="Entry note")
        self.inventory["functions"][1].update(comment=None, entry_pre_comment=None)
        fields = [{"offset": 0, "name": "a,b", "type": "/int", "bit_size": 3}]
        self.inventory["structs"][0].update(size=4, alignment=4, packed=False,
                                            description="example", fields=fields)
        self.inventory["structs"].append({"path": "/alpha", "fields": []})
        self.manifest["structs"]["/test/example"] = {
            "status": "mapped", "rust": [], "evidence": [], "notes": "reviewed"}
        with tempfile.TemporaryDirectory() as directory:
            directory = Path(directory)
            inventory = directory / "inventory.json"
            manifest = directory / "manifest.json"
            output = directory / "report.json"
            structs = directory / "structs.csv"
            functions = directory / "functions.csv"
            inventory.write_text(json.dumps(self.inventory), encoding="utf-8")
            manifest.write_text(json.dumps(self.manifest), encoding="utf-8")
            run = subprocess.run([sys.executable, str(root / "scripts/progress-report.py"),
                                  str(inventory), "--manifest", str(manifest),
                                  "--json", str(output), "--csv", str(functions),
                                  "--structs-csv", str(structs)],
                                 capture_output=True, text=True)
            self.assertEqual(run.returncode, 0, run.stderr)
            for path in (functions, structs):
                self.assertIn(b"\n", path.read_bytes())
                self.assertNotIn(b"\r\n", path.read_bytes())
            self.assertEqual(json.loads(output.read_text())["structs"][0]["fields"], fields)
            with functions.open(newline="", encoding="utf-8") as file:
                function_rows = list(csv.DictReader(file))
            self.assertEqual(function_rows[0]["comment"],
                             'A comment, with "quotes"\\r\\nand a \\\\n literal\\n\\nEntry note')
            self.assertEqual(function_rows[1]["comment"], "")
            self.assertEqual(len(functions.read_text().splitlines()), len(function_rows) + 1)
            self.assertEqual(json.loads(output.read_text())["functions"][0]["comment"], comment)
            with structs.open(newline="", encoding="utf-8") as file:
                rows = list(csv.DictReader(file))
            self.assertEqual([row["path"] for row in rows], ["/alpha", "/test/example"])
            self.assertEqual(rows[0]["status"], "unknown")
            self.assertEqual(rows[1]["status"], "mapped")
            self.assertEqual(rows[1]["notes"], "reviewed")
            self.assertEqual(json.loads(rows[1]["fields"]), fields)


if __name__ == "__main__":
    unittest.main()
