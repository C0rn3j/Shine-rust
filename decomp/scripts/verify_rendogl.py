#!/usr/bin/env python3
"""Verify VC6 function bytes at RendOGL's original addresses, including fixups."""

import argparse
import csv
import hashlib
import json
import re
import struct
from pathlib import Path

from diff_func import CONFIG_PATH, DECOMP_ROOT, obj_path_for
from pe_relocations import check_section_sites, check_sites, highlow_sites
import rendogl_pe


# Keep the regression check active for matched siblings in unfinished units.
# --all and explicit --unit selections always check every requested function.
PENDING = {
    0x2000F870, 0x20010890,
    0x20015D30, 0x20016B80, 0x20017820,
    0x20002F40,
    0x20006E80, 0x2000AE30, 0x2000C160, 0x200139F0, 0x20013FA0,
    0x2001CC80, 0x2001D420, 0x2001D800, 0x2001DB40, 0x2001F4D0,
    0x20020790, 0x20020DB0, 0x20021950, 0x200221C0,
    0x20022980, 0x20022AD0, 0x200233A0, 0x20023920, 0x2002BC20, 0x2002C180, 0x2002C5B0,
    0x2002D060, 0x2002D4A0, 0x2002DC90, 0x2002DD70, 0x200305C0,
    0x20032D10, 0x20032FA0, 0x20059300,
    0x200369C0, 0x20038780, 0x200389D0, 0x20038D40, 0x20039570, 0x2003A3A0,
    0x2003CA40, 0x2003F840, 0x200407C0, 0x20040DC0,
    0x20042050, 0x20042840, 0x20042AA0, 0x200430E0, 0x200438D0, 0x20043A70,
    0x200440F0, 0x20044410,
    0x20048720, 0x20048C40, 0x20049C30, 0x20049D90,
    0x2004B250, 0x2004B660, 0x2004B7F0, 0x2004BB30, 0x2004C860,
    0x2004EDE0, 0x20051BE0, 0x20054460, 0x200563B0, 0x20056660, 0x20056B90,
    0x20058370, 0x20058930, 0x200604A0, 0x20060580,
    0x2006CD80, 0x2006E400, 0x20076D10, 0x2007C9B0,
    0x200817F0, 0x20081A50, 0x20081DB0, 0x200888A0,
}

GUARDS = {
    "procedure_registry": 0x2012EC8C,
    "animation_registry": 0x202144B8,
    "fan_3d": 0x202146B0,
    "fan_2d": 0x202FA6D0,
    "flare_registry": 0x2049C7E0,
    "light_materials": 0x204B8E90,
    "pixel_shader_registry": 0x204FF3B8,
    "vertex_program_registry": 0x20552E78,
    "names": 0x2056F104,
}

# Verify folded COMDATs against the same code as the primary function,
# without counting those bytes a second time.
FOLDED = {
    "effector_copy": {
        "?Realloc@?$OGLTArray@PAUOGLHardwarePass@@@@QAEXXZ": 0x2001C970,
        "?Realloc@?$OGLTArray@UOGLEffectorLayer@@@@QAEXXZ": 0x20040FE0,
        "?Realloc@?$OGLTArray@UOGLVertexWaveDeform@@@@QAEXXZ": 0x2001C910,
    },
    "smd_bone_load": {
        "??1OGLSmdFace@@QAE@XZ": 0x2001CB10,
        "?Grow@?$OGLTArray@UOGLSmdFace@@@@QAEXH@Z": 0x200227B0,
        "?Grow@?$OGLTArray@PAUOGLSmdBoneLink@@@@QAEXH@Z": 0x2001C840,
        "?Grow@?$OGLTArray@PAUOGLSmdBone@@@@QAEXH@Z": 0x2001C840,
        "?Realloc@?$OGLTArray@UOGLSmdRenderItem@@@@QAEXXZ": 0x2001C890,
        "?Realloc@?$OGLTArray@PAUOGLSmdBone@@@@QAEXXZ": 0x2001C970,
        "?Append@?$OGLTArray@PAUOGLEffector@@@@QAEXPAUOGLEffector@@@Z": 0x20022690,
    },
    "smd_coordinates": {
        **{f"?Realloc@?$OGLTArray@{ty}@@QAEXXZ": 0x2001C970 for ty in (
            "PAUOGLSmdBone@@", "PAUOGLSmdJoint@@", "PAUOGLSmdAliasGroup@@",
            "PAUOGLSmdAction@@", "PAUOGLSmdBoneTrack@@", "PAUOGLSmdBoneLink@@",
            "UOGLSmdShadowEdge@@", "UOGLSmdShadowFace@@",
        )},
        "?Realloc@?$OGLTArray@UOGLSmdTexCoord@@@@QAEXXZ": 0x2001C940,
        "?Realloc@?$OGLTArray@UOGLSmdVertex@@@@QAEXXZ": 0x2001C910,
        "?Realloc@?$OGLTArray@UOGLSmdKeyFrame@@@@QAEXXZ": 0x2001C910,
        "?Realloc@?$OGLTArray@UOGLSmdAlias@@@@QAEXXZ": 0x2001CA20,
        "?Realloc@?$OGLTArray@UOGLSmdActionParameter@@@@QAEXXZ": 0x2001C7C0,
        "?Realloc@?$OGLTArray@UOGLSmdFace@@@@QAEXXZ": 0x2001C7F0,
        "?Shrink@?$OGLTArray@PAUOGLEffector@@@@QAEXXZ": 0x2001C570,
        "?Shrink@?$OGLTArray@UOGLSmdJointInfluence@@@@QAEXXZ": 0x2001C5D0,
        "?Shrink@?$OGLTArray@UOGLSmdDependencyGroup@@@@QAEXXZ": 0x2001C630,
    },
    "smd_joints": {
        "??0?$OGLTArray@UOGLSmdWeight@@@@QAE@XZ": 0x2004A2A0,
        "??1?$OGLTArray@UOGLSmdWeight@@@@QAE@XZ": 0x20013200,
    },
    "smd_lifetime": {
        "?Slot0c@OGLSmdModel@@UAEXI@Z": 0x200036D0,
        **{f"??1?$OGLTArray@{ty}@@QAE@XZ": 0x20013200 for ty in (
            "UOGLSmdWeight@@", "UOGLSmdFace@@", "PAUOGLSmdBoneLink@@", "PAUOGLEffector@@",
            "UOGLSmdRenderItem@@", "UOGLSmdShadowEdge@@", "UOGLSmdShadowFace@@",
            "UOGLSmdJointInfluence@@", "UOGLSmdDependencyGroup@@", "UOGLSmdVertex@@",
            "UOGLSmdTexCoord@@", "PAUOGLSmdBone@@", "PAUOGLSmdJoint@@",
            "UOGLStride14@@", "UOGLSmdAlias@@", "PAUOGLSmdAliasGroup@@",
        )},
        **{f"?Free@?$OGLTArray@{ty}@@QAEXXZ": 0x20013200 for ty in (
            "H", "UOGLSmdDependencyGroup@@", "UOGLStride14@@", "UOGLSmdAlias@@", "PAUOGLSmdAliasGroup@@",
        )},
    },
    "bsp_lifetime": {
        **{f"??1?$OGLTArray@{ty}@@QAE@XZ": 0x20013200 for ty in (
            "H", "E", "UOGLBspSubmodel@@", "UOGLPlane@@", "UOGLBspLeaf@@",
            "UOGLBspNode@@", "UOGLBspTextureInfo@@", "UOGLBspSurfaceLightmap@@",
            "PAUOGLBspSurfaceLightmap@@", "UOGLBspBrush@@", "UOGLBspBrushSide@@",
            "UOGLBspFogVolume@@", "UOGLSurfaceStyle@@", "UOGLBspArea@@",
            "UOGLWorldLightGridSample@@",
        )},
        **{f"?Free@?$OGLTArray@{ty}@@QAEXXZ": 0x20013200 for ty in (
            "H", "E", "UOGLBspArea@@", "UOGLWorldLightGridSample@@",
        )},
    },
    "flare_emit": {
        "??1OGLLightFlareInstance@@UAE@XZ": 0x2000E200,
        "??_GOGLLightFlareInstance@@UAEPAXI@Z": 0x200412D0,
    },
    "flare_depth": {
        "?QueueSurfaceWithLights@OGLLightFlareInstance@@UAEXPAUOGLBspSurfaceLightmap@@I@Z": 0x20022A70,
    },
    "branch_params": {
        "?QueueSurfaceWithLights@OGLProceduralBranch@@UAEXPAUOGLBspSurfaceLightmap@@I@Z": 0x20022A70,
    },
    "terrain_dtor": {
        "??1?$OGLTArray@PAUOGLTerrainSector@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLTerrainSpatialNode@@@@QAE@XZ": 0x20013200,
    },
    "terrain_sector": {
        "??1?$OGLTArray@UOGLTerrainSectorSampleAux@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLTerrainCollisionPlane@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLTerrainCollisionFace@@@@QAE@XZ": 0x20013200,
    },
    "terrain_build": {
        "??1?$OGLTArray@UOGLTerrainSectorSampleAux@@@@QAE@XZ": 0x20013200,
    },
    "procedural_mesh": {
        "??1?$OGLTArray@I@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLVec3@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLMeshUV@@@@QAE@XZ": 0x20013200,
    },
    "create_element": {
        "??1OGLClientEffect@@UAE@XZ": 0x2000E200,
    },
    "particle_defaults": {"??0Secondary@OGLParticleSprayData@@QAE@XZ": 0x2002F230},
    "particle_lifetime": {"??0OGLVec3@@QAE@XZ": 0x2002F230},
    "proc_base": {
        "?Reset@OGLTextureProcedure@@UAEXE@Z": 0x200036D0,
        "?StepFixedTimestep@OGLTextureProcedure@@UAEXH@Z": 0x200036D0,
        "?Drag@OGLTextureProcedure@@UAEXIMM@Z": 0x2000C090,
        "?Click@OGLTextureProcedure@@UAEXIMM@Z": 0x2000C090,
        "?Slot38@OGLGlassProcedure@@UAEXIMM@Z": 0x20003790,
        "?UnregisterSlot@OGLWaterProcedure@@UAEXXZ": 0x20004950,
    },
    "procedure_lifetime": {"??1OGLAnimatedProcedure@@UAE@XZ": 0x20003780},
    "build_entry": {"??1?$OGLTArray@PAUOGLTexCoordModifier@@@@QAE@XZ": 0x20013200},
    "effector_init": {
        "??0?$OGLTArray@H@@QAE@XZ": 0x2004A2A0,
        "??1?$OGLTArray@H@@QAE@XZ": 0x20013200,
    },
    "smd_cleanup": {
        "??1?$OGLTArray@PAUOGLSmdAction@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLSmdActionParameter@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@PAUOGLSmdBoneTrack@@@@QAE@XZ": 0x20013200,
        "?Free@?$OGLTArray@UOGLSmdActionParameter@@@@QAEXXZ": 0x20013200,
        "?Free@?$OGLTArray@PAUOGLSmdBoneTrack@@@@QAEXXZ": 0x20013200,
    },
    "fan_2d": {"??1OGLQueuedFan2D@@QAE@XZ": 0x2000E200},
    "smd_pool": {"??1OGLRenderBatch@@QAE@XZ": 0x2001CB10},
    "smd_update": {"??1?$OGLTArray@UOGLSmdKeyFrame@@@@QAE@XZ": 0x20013200},
    "image_init": {"?instance@?$OGLImageStatics@UOGLImageLifetime@@@@$E": 0x2001CB10},
    "program_lifetime": {
        "?ParseVertexProgramScript@OGLVertexProgramInterface@@UAEHPADPAUOGLEffector@@@Z": 0x2006E950,
        "?CompileAndUploadVertexProgram@OGLVertexProgramInterface@@UAEHXZ": 0x2006E960,
        "?BindOrDisableVertexProgram@OGLVertexProgramInterface@@UAEHH@Z": 0x2006E970,
        "??1?$OGLTArray@UOGLMatrixTrack@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLProgramParameter@@@@QAE@XZ": 0x20013200,
    },
    "program_lookup": {
        "??_GOGLPixelShader@@UAEPAXI@Z": 0x2006E350,
        "??_GOGLVertexProgram@@UAEPAXI@Z": 0x200817D0,
    },
    "pixel_shader": {"??1?$OGLTArray@E@@QAE@XZ": 0x20013200},
    "script_lookup": {"??1OGLInternedNameHandle@@QAE@XZ": 0x2001CB10},
    "script_index": {"??1OGLInternedNameHandle@@QAE@XZ": 0x2001CB10},
    "smm_lifetime": {
        "??1OGLClientEffect@@UAE@XZ": 0x2000E200,
        "??1?$OGLTArray@I@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLSmmFrame@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLSmmTriangle@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLSmmTexCoord@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@PAUOGLEffector@@@@QAE@XZ": 0x20013200,
    },
    "element_base": {
        "??1OGLLightFlareElement@@UAE@XZ": 0x2000E200,
        "?Slot04@OGLClientEffect@@UAEXXZ": 0x2001CB10,
        "?Slot08@OGLClientEffect@@UAEHII@Z": 0x2006E950,
        "?Slot0c@OGLClientEffect@@UAEHI@Z": 0x2006E970,
        "?QueueSurface@OGLClientEffect@@UAEXPAUOGLBspSurfaceLightmap@@@Z": 0x2000C5D0,
        "?DrawWithLayer@OGLClientEffect@@UAEXPAXPAUOGLEffectorLayer@@@Z": 0x2000E2C0,
        "?CompileDisplayList@OGLClientEffect@@UAEXXZ": 0x2001CB10,
    },
    "model_base": {
        "?LoadModel@OGLModelBase@@UAEXXZ": 0x2001CB10,
        "?CullAndQueueInlineBrushModel@OGLModelBase@@UAEXXZ": 0x2001CB10,
        "?Slot0c@OGLModelBase@@UAEXI@Z": 0x2000C5D0,
        "?UpdateSmdActionsWithoutEventTimingWrite@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@PAXM@Z": 0x2000C5F0,
        "?UpdateSmdActionsWithEventTiming@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@PAXM@Z": 0x2000C5F0,
        "?ClearSmdActionSlotsByMask@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@I@Z": 0x2006E950,
        "?GetSmdBoneAttachmentWorldPosition@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@PADPAM@Z": 0x2000C5F0,
        "?ApplySmdModelActionTracks@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@H@Z": 0x2006E950,
        "?ApplySmdModelActionPose@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@HM@Z": 0x2000C5F0,
        "?SaveSmdModelActionSlotState@OGLModelBase@@UAEHPAUOGLSmdModelAnimState@@M@Z": 0x2006E950,
        "?ReturnOneSmdModelSlot@OGLModelBase@@UAEHHHHH@Z": 0x2000C610,
        "?GetSmdBoneGroupIndex@OGLModelBase@@UAEHH@Z": 0x2006E970,
        "?GetSmdBoneGroupFlags@OGLModelBase@@UAEHH@Z": 0x2006E970,
        "?GetSmdBoneCount@OGLModelBase@@UAEHXZ": 0x2006E960,
        "?GetSmdBoneGroupCount@OGLModelBase@@UAEHXZ": 0x2006E960,
        "?LookupSmdNamedBoneAliasIndex@OGLModelBase@@UAEHPAD@Z": 0x2006E970,
        "?GetSmdBoneBounds@OGLModelBase@@UAEXHPAM0@Z": 0x2000C090,
        "?GetSmdBoneMaterialCount@OGLModelBase@@UAEHH@Z": 0x2006E970,
    },
    "hw_effector_section": {
        "??1?$OGLTArray@UOGLEffectorHardwarePassEntry@@@@QAE@XZ": 0x20013200,
        "?Free@?$OGLTArray@UOGLEffectorHardwarePassEntry@@@@QAEXXZ": 0x20013200,
    },
    "texture_layers": {
        "??1?$OGLTArray@PAUOGLTexCoordModifier@@@@QAE@XZ": 0x20013200,
        "??1?$OGLTArray@UOGLEffectorHardwarePassEntry@@@@QAE@XZ": 0x20013200,
    },
}

ELEMENT_TABLES = {
    "branch_lifetime": (("OGLProceduralBranch", 29),),
    "procedural_mesh": (("OGLStripMesh", 16), ("OGLProceduralBranchDetailMesh", 16)),
    "particle_lifetime": [("OGLParticleSpray", 16)],
    "model_base": (("OGLModelBase", 26), ("OGLInlineBrushModel", 26)),
    "element_base": (("OGLClientEffect", 16),),
    "effector_script": (("OGLLightFlareElement", 16),),
    "flare_emit": (("OGLLightFlareInstance", 16),),
    "smm_lifetime": (("OGLSmmModel", 26), ("OGLSmmMeshRenderElement", 16)),
    "bsp_lifetime": (("OGLBspModel", 30),),
    "smd_lifetime": (("OGLSmdModel", 26),),
    "surface_lifetime": (("OGLFaceRenderElement", 16), ("OGLCurveRenderElement", 18)),
    "world_elements": (("OGLWorldModelRenderElement", 16), ("OGLSkyZoneRenderElement", 16)),
}

PROCEDURE_TABLES = {
    "OGLTextureProcedure": (0x2008F4F8, 13),
    "OGLGlassProcedure": (0x2008F52C, 15),
    "OGLAnimatedProcedure": (0x2008F568, 14),
    "OGLWaterPhongProcedure": (0x2008F5A0, 15),
    "OGLWaterWarpProcedure": (0x2008F5DC, 15),
    "OGLWaterProcedure": (0x2008F618, 15),
    "OGLSparksProcedure": (0x2008F6B8, 14),
}

PROGRAM_TABLES = {
    "OGLPixelShader": 0x200953A4, "OGLPixelShaderInterface": 0x200953B4,
    "OGLVertexProgram": 0x200956B4, "OGLVertexProgramInterface": 0x200956C4,
    "OGLVertexProgramBase": 0x200956D4,
    "OGLConstantComponent": 0x200956E4, "OGLWaveComponent": 0x200956E8,
}

# Each unit's keyword arrays are contiguous. Counts omit the final null
# record. The parser's default delimiter is a single string pointer.
SCRIPT_DATA = {
    "hw_effector_section": [(0x200A6EE8, 4)],
    "hw_effector_layer": [(0x200A6ED0, 2)],
    "procedure_parse": [(0x2009CE28, 5), (0x2009CE58, 11), (0x2009CFE8, 8), (0x2009D030, 11)],
    "smd_script": [(0x2009EA38, 2)],
    "branch_script": [(0x2009F848, 12)],
    "particle_movement": [(0x2009FF60, 1), (0x2009FF70, 1), (0x2009FF80, 1),
                          (0x2009FF90, 3), (0x2009FFB0, 4), (0x2009FFD8, 28), (0x200A00C0, 9)],
    "smd_text": [(0x2009EFA0, 1), (0x2009EFB0, 14), (0x2009F028, 1),
                 (0x2009F038, 2), (0x2009F050, 2), (0x2009F068, 4), (0x2009F090, 5)],
    "script_tokens": [(0x200AD578, None)],
    "light_flare": [(0x2009FCE0, 7)],
    "sequence_script": [(0x200A0F48, 4)],
    "script_lookup": [(0x200A0BF0, 4)],
    "script_index": [(0x200A0BC8, 4)],
    "wave_script": [(0x200A0C38, 6)],
    "effector_parameters": [(0x200A0C70, 8), (0x200A0CB8, 4)],
    "material_script": [(0x200A0CE0, 7), (0x200A0D20, 5)],
    "texcoord_script": [
        (0x200A0E50, 4), (0x200A0E78, 2), (0x200A0E90, 2), (0x200A0EA8, 5),
        (0x200A0ED8, 2), (0x200A0EF0, 2), (0x200A0F08, 7),
    ],
    "pixel_shader": [(0x200AB150, 4)],
    "surface_script": [(0x200A1070, 3), (0x200A1090, 32)],
    "effector_script": [(0x200A1198, 13)],
    "flare_script": [(0x200A1208, 4), (0x200A1230, 1)],
    "vertex_script": [(0x200ACB60, 3), (0x200ACB80, 4)],
}

SCANNER_TABLES = {
    "_rc_accept": (0x20090968, 604),
    "_rc_classes": (0x20090BC4, 1024),
    "_rc_meta": (0x20090FC4, 192),
    "_rc_base": (0x20091084, 606),
    "_rc_fallback": (0x200912E4, 606),
    "_rc_next": (0x20091544, 1166),
    "_rc_check": (0x200919D4, 1166),
    "_ts_accept": (0x20092860, 794),
    "_ts_classes": (0x20092B7C, 1024),
    "_ts_meta": (0x20092F7C, 216),
    "_ts_base": (0x20093054, 796),
    "_ts_fallback": (0x20093370, 796),
    "_ts_next": (0x2009368C, 1784),
    "_ts_check": (0x20093D84, 1784),
}

# COMDAT sizes before alignment. The type_info vftable symbol has a four-byte
# complete object locator immediately before it. The pointer exception types
# occur in many objects; retain one copy of each from procedure_frame.
TYPE_DATA = {
    "renderer_rtti": {
        "??_R0?AVtype_info@@@8": 24, "??_R1A@?0A@A@type_info@@8": 24,
        "??_R2type_info@@8": 5, "??_R3type_info@@8": 16,
        "??_R4type_info@@6B@": 20, "??_7type_info@@6B@": 8,
    },
    "procedure_frame": {
        "??_R0PAX@8": 13, "??_R0PAD@8": 13, "__CT??_R0PAX@84": 28,
        "__CT??_R0PAD@84": 28, "__CTA2PAD": 12, "__TI2PAD": 16,
    },
}

STATIC_DATA = {
    "curve_normals": {"_g_curveNeighbors": 64},
    "math_util": {"_g_aIdentity4x4": 64},
    "particle_render": {"_g_anParticle_quad_indices": 24},
    "proc_base": {
        "_g_pWaterKernelPixelData": 4, "_g_pWaterKernelSimBuffer": 4,
        "_g_pWaterKernelWaveLookup": 4, "_g_pWaterKernelColorLookup": 4,
        "_g_nWaterKernelHalfWidth": 4, "_g_nWaterKernelHalfHeight": 4,
        "_g_pWaterKernelKey": 4, "_g_pWaterKernelEvenKey": 4, "_g_pWaterKernelOddKey": 4,
        "_g_pWaterKernelEvenPixels": 4, "_g_pWaterKernelOddPixels": 4,
        "_g_nWaterKernelSimByteSize": 4,
    },
    "procedure_frame": {
        "_g_pSparkFilterPixels": 4, "_g_pSparkFilterHeat": 4,
        "_g_nSparkFilterWidth": 4, "_g_nSparkFilterHeight": 4, "_g_pSparkFilterEnd": 4,
        "_g_nSparkFilterSpanA": 4, "_g_nSparkFilterSpanB": 4, "_g_pSparkFilterRowEnd": 4,
        "_g_dwSparkFilterFirstPixel": 4, "_g_abSparkFilterRows": 65536,
    },
    "procedure_lookup": {"_DAT_2009cdb8": 28},
    "world_transform": {"_g_aEngine_to_gl_matrix": 64},
    "scene": {"_g_aflDefault_sun_dir": 12},
    "world_fog": {"_g_glFogMode": 4},
    "render_state": {"_g_nGl_cull_face_mode": 4},
    "nv_lexer": {name: size for name, (_, size) in SCANNER_TABLES.items()},
    "texture_pixels": {"_g_anMipmap_filter_kernel": 36},
    "names": {"_g_aBuiltinNames": 152, "_g_aNameCrcTable": 1024},
    "random_fraction": {"?g_randomMultiplier@@3NB": 8, "?g_randomModulus@@3NB": 8},
}

IMAGE_CLASSES = (
    ("OGLImage", 0x20086500), ("OGLTiffImage", 0x200886E0),
    ("OGLTargaImage", 0x200888A0), ("OGLJpegImage", 0x200890A0),
    ("OGLPcxImage", 0x20089380), ("OGLBmpImage", 0x20089A40),
    ("OGLDdsImage", 0x20089B10), ("OGLGifImage", 0x20089D00),
    ("OGLPngImage", 0x2008A8D0),
)

# VC6 .text$x section start and FuncInfo VA, keyed by the protected routine.
# The two SMD handlers follow an eight-byte destructor cleanup in .text$x.
HANDLERS = {
    0x20001000: (0x2008BA90, 0x20095888),
    0x200010A0: (0x2008BAA0, 0x200958F0),
    0x200029B0: (0x2008BAB0, 0x20095958),
    0x20002A60: (0x2008BAC0, 0x200959C0),
    0x20002B80: (0x2008BAD0, 0x20095A28),
    0x20002F40: (0x2008BB20, 0x20095AC0),
    0x20003060: (0x2008BB30, 0x20095B28),
    0x200032F0: (0x2008BB40, 0x20095B90),
    0x200034A0: (0x2008BB50, 0x20095BF8),
    0x200036E0: (0x2008BB60, 0x20095C60),
    0x20003960: (0x2008BB80, 0x20095C88),
    0x20004830: (0x2008BBA0, 0x20095CB0),
    0x200048C0: (0x2008BBC0, 0x20095CE0),
    0x20004A90: (0x2008BBD0, 0x20095D48),
    0x20005370: (0x2008BBF0, 0x20095E18),
    0x20005730: (0x2008BC00, 0x20095E80),
    0x200058B0: (0x2008BC10, 0x20095EE8),
    0x20005A10: (0x2008BC20, 0x20095F50),
    0x20005CD0: (0x2008BC40, 0x20095F80),
    0x20006310: (0x2008BC50, 0x20095FE8),
    0x20006490: (0x2008BC60, 0x20096050),
    0x200071E0: (0x2008BC70, 0x200960B8),
    0x200078A0: (0x2008BCA0, 0x20096148),
    0x20007D30: (0x2008BCB0, 0x200961B0),
    0x2000AE30: (0x2008BCC0, 0x20096218),
    0x2000AF80: (0x2008BCD0, 0x20096280),
    0x2000B750: (0x2008BCF0, 0x200962A8),
    0x2002C180: (0x2008C6D0, 0x20097750),
    0x20023AE0: (0x2008C440, 0x200970E8),
    0x200244F0: (0x2008C4F0, 0x20097178),
    0x200246D0: (0x2008C500, 0x200971E0),
    0x20024900: (0x2008C510, 0x20097248),
    0x2001B260: (0x2008C220, 0x20096D70),
    0x2005AEA0: (0x2008D140, 0x20099B20),
    0x20075380: (0x2008D280, 0x20099F78),
    0x20079F90: (0x2008D330, 0x2009A080),
    0x2007A0F0: (0x2008D340, 0x2009A0E8),
    0x2007A4C0: (0x2008D350, 0x2009A150),
    0x2007AE10: (0x2008D370, 0x2009A220),
    0x2007B0D0: (0x2008D380, 0x2009A288),
    0x20030D20: (0x2008C7F0, 0x20097BB0),
    0x2007BF50: (0x2008D3A0, 0x2009A358),
    0x2007C120: (0x2008D3B0, 0x2009A3C0),
    0x2007C2D0: (0x2008D3C0, 0x2009A428),
    0x2007C460: (0x2008D3D0, 0x2009A490),
    0x2002C540: (0x2008C6E0, 0x200977B8),
    0x2002C5B0: (0x2008C700, 0x200977E0),
    0x2002C7D0: (0x2008C730, 0x20097818),
    0x2002F640: (0x2008C7C0, 0x20097B20),
    0x2002E860: (0x2008C750, 0x20097848),
    0x2002E910: (0x2008C760, 0x200978B0),
    0x2002E9C0: (0x2008C770, 0x20097918),
    0x2002EA70: (0x2008C780, 0x20097980),
    0x2002EC50: (0x2008C790, 0x200979E8),
    0x2002EE60: (0x2008C7A0, 0x20097A50),
    0x2002F240: (0x2008C7B0, 0x20097AB8),
    0x2000C730: (0x2008BD00, 0x20096310),
    0x2000C880: (0x2008BD50, 0x20096358),
    0x2000E070: (0x2008BD70, 0x20096388),
    0x2000E370: (0x2008BD80, 0x200963F0),
    0x2000E9C0: (0x2008BE80, 0x200964E0),
    0x200103C0: (0x2008BF20, 0x200966C8),
    0x20012CB0: (0x2008BF40, 0x20096798),
    0x20012D40: (0x2008BF50, 0x20096800),
    0x20013330: (0x2008BF60, 0x20096868),
    0x200134A0: (0x2008BF80, 0x20096890),
    0x200136B0: (0x2008BFA0, 0x200968B8),
    0x20013B60: (0x2008C020, 0x20096918),
    0x20013F10: (0x2008C0B0, 0x20096980),
    0x20014070: (0x2008C0D0, 0x200969A8),
    0x200143B0: (0x2008C0F0, 0x200969D0),
    0x20014A70: (0x2008C110, 0x20096A00),
    0x20015150: (0x2008C130, 0x20096A30),
    0x20015840: (0x2008C150, 0x20096A60),
    0x20015B50: (0x2008C170, 0x20096A88),
    0x20015D30: (0x2008C180, 0x20096AF0),
    0x200161F0: (0x2008C190, 0x20096B98),
    0x20016B80: (0x2008C1A0, 0x20096C00),
    0x200170E0: (0x2008C1C0, 0x20096C70),
    0x20029A20: (0x2008C6B0, 0x20097728),
    0x200411A0: (0x2008CC10, 0x20098A18),
    0x2000EF40: (0x2008BEB0, 0x20096560),
    0x2000EFF0: (0x2008BEC0, 0x200965C8),
    0x2000F0D0: (0x2008BED0, 0x20096630),
    0x2001C690: (0x2008C230, 0x20096DD8),
    0x2001C740: (0x2008C250, 0x20096E00),
    0x2001CC80: (0x2008C270, 0x20096E28),
    0x2001DB40: (0x2008C2A0, 0x20096E60),
    0x2001FEE0: (0x2008C2B0, 0x20096EC8),
    0x20020790: (0x2008C2D0, 0x20096EF0),
    0x20020DB0: (0x2008C2F0, 0x20096F18),
    0x20021BF0: (0x2008C320, 0x20096F48),
    0x20021FF0: (0x2008C370, 0x20096F98),
    0x20022090: (0x2008C390, 0x20096FC0),
    0x20022980: (0x2008C3B0, 0x20096FE8),
    0x20022AD0: (0x2008C3D0, 0x20097018),
    0x20022FC0: (0x2008C410, 0x20097058),
    0x200233A0: (0x2008C430, 0x20097080),
    0x200256D0: (0x2008C540, 0x20097280),
    0x20025AC0: (0x2008C560, 0x200972F8),
    0x20025B80: (0x2008C580, 0x20097328),
    0x20025C10: (0x2008C590, 0x20097390),
    0x20025DC0: (0x2008C5A0, 0x200973F8),
    0x20028AC0: (0x2008C650, 0x20097560),
    0x200265A0: (0x2008C630, 0x20097538),
    0x20028B70: (0x2008C670, 0x20097588),
    0x20028C70: (0x2008C680, 0x200975F0),
    0x20028D70: (0x2008C690, 0x20097658),
    0x20028DF0: (0x2008C6A0, 0x200976C0),
    0x20030B70: (0x2008C7E0, 0x20097B48),
    0x20036640: (0x2008C850, 0x20097CB8),
    0x200367A0: (0x2008C860, 0x20097D20),
    0x200369C0: (0x2008C880, 0x20097D50),
    0x20038780: (0x2008C950, 0x20097E08),
    0x20038D40: (0x2008C970, 0x20097E78),
    0x20039570: (0x2008C990, 0x20097EA0),
    0x20039700: (0x2008C9A0, 0x20097F08),
    0x20039DC0: (0x2008C9C0, 0x20097F30),
    0x20039EB0: (0x2008C9D0, 0x20097F98),
    0x2003A0D0: (0x2008C9E0, 0x20098000),
    0x2003A3A0: (0x2008C9F0, 0x20098068),
    0x2003A820: (0x2008CA00, 0x200980D0),
    0x2003BC80: (0x2008CA20, 0x200981A0),
    0x2003BE00: (0x2008CA30, 0x20098208),
    0x2003BF40: (0x2008CA40, 0x20098270),
    0x2003C080: (0x2008CA50, 0x200982D8),
    0x2003C210: (0x2008CA60, 0x20098340),
    0x2003C370: (0x2008CA70, 0x200983A8),
    0x2003C4B0: (0x2008CA80, 0x20098410),
    0x2003CA40: (0x2008CA90, 0x20098478),
    0x2003EBE0: (0x2008CAC0, 0x20098558),
    0x2003EE00: (0x2008CAD0, 0x200985C0),
    0x2003F230: (0x2008CAE0, 0x20098628),
    0x2003F840: (0x2008CAF0, 0x20098690),
    0x2003FB20: (0x2008CB00, 0x200986F8),
    0x200402C0: (0x2008CB50, 0x200987E8),
    0x200404C0: (0x2008CB60, 0x20098850),
    0x20040860: (0x2008CB70, 0x200988B8),
    0x200409A0: (0x2008CBA0, 0x200988F0),
    0x20040DC0: (0x2008CBC0, 0x20098918),
    0x20041010: (0x2008CBE0, 0x20098940),
    0x200410A0: (0x2008CC00, 0x200989B0),
    0x20041200: (0x2008CC30, 0x20098A40),
    0x200412F0: (0x2008CC40, 0x20098AA8),
    0x20041470: (0x2008CC50, 0x20098B10),
    0x20041600: (0x2008CC60, 0x20098B78),
    0x20041780: (0x2008CC70, 0x20098BE0),
    0x20041830: (0x2008CC90, 0x20098C08),
    0x20041A70: (0x2008CCA0, 0x20098C70),
    0x20041B00: (0x2008CCB0, 0x20098CD8),
    0x20041B80: (0x2008CCC0, 0x20098D40),
    0x200464C0: (0x2008CCD0, 0x20098DA8),
    0x20046770: (0x2008CCE0, 0x20098E10),
    0x20049D90: (0x2008CD00, 0x20098EE0),
    0x2004B3A0: (0x2008CD10, 0x20098F48),
    0x2004B660: (0x2008CD20, 0x20098FB0),
    0x2004B7F0: (0x2008CD30, 0x20099018),
    0x2004C510: (0x2008CD40, 0x20099080),
    0x2004D0D0: (0x2008CDA0, 0x200990E0),
    0x200552B0: (0x2008CF80, 0x20099308),
    0x20055490: (0x2008CFA0, 0x20099330),
    0x200555B0: (0x2008CFD0, 0x20099368),
    0x20055D00: (0x2008CFF0, 0x20099390),
    0x20055DB0: (0x2008D000, 0x200993F8),
    0x20055E50: (0x2008D010, 0x20099460),
    0x20056880: (0x2008D020, 0x200994C8),
    0x20056960: (0x2008D030, 0x20099530),
    0x20056F20: (0x2008D040, 0x20099598),
    0x20057030: (0x2008D050, 0x20099600),
    0x20057900: (0x2008D070, 0x200996D0),
    0x20057A50: (0x2008D080, 0x20099738),
    0x20057BE0: (0x2008D090, 0x200997A0),
    0x20057D00: (0x2008D0A0, 0x20099808),
    0x20057E00: (0x2008D0B0, 0x20099870),
    0x200581A0: (0x2008D0C0, 0x200998D8),
    0x20058370: (0x2008D0D0, 0x20099940),
    0x20058CD0: (0x2008D0E0, 0x200999A8),
    0x20058DE0: (0x2008D100, 0x200999D8),
    0x20058F80: (0x2008D110, 0x20099A40),
    0x2005AC90: (0x2008D130, 0x20099AB8),
    0x2005B4C0: (0x2008D150, 0x20099B88),
    0x2005B550: (0x2008D160, 0x20099BF0),
    0x2005B640: (0x2008D170, 0x20099C58),
    0x2005FAB0: (0x2008D180, 0x20099CC0),
    0x2006CD80: (0x2008D1A0, 0x20099CE8),
    0x2006E370: (0x2008D200, 0x20099D40),
    0x2006E460: (0x2008D220, 0x20099D68),
    0x2006E650: (0x2008D230, 0x20099DD0),
    0x200767B0: (0x2008D290, 0x20099FE0),
    0x20076B50: (0x2008D2E0, 0x2009A030),
    0x20080740: (0x2008D440, 0x2009A570),
    0x200817F0: (0x2008D458, 0x2009A5D8),
    0x200819D0: (0x2008D490, 0x2009A620),
    0x20081BB0: (0x2008D4B0, 0x2009A648),
    0x20081DB0: (0x2008D4C0, 0x2009A6B0),
    0x20086790: (0x2008D4D0, 0x2009A718),
    0x200886E0: (0x2008D560, 0x2009A7A0),
    0x200888A0: (0x2008D580, 0x2009A7C8),
    0x200890A0: (0x2008D5A0, 0x2009A7F0),
    0x20089380: (0x2008D5C0, 0x2009A818),
    0x20089A40: (0x2008D5E0, 0x2009A840),
    0x20089B10: (0x2008D600, 0x2009A868),
    0x2008A8D0: (0x2008D640, 0x2009A8B8),
}


def addresses(config):
    with (DECOMP_ROOT.parent / "progress/RendOGL-globals.csv").open(newline="") as stream:
        globals_by_name = {}
        duplicates = set()
        for row in csv.DictReader(stream):
            name = row["name"]
            if name in globals_by_name:
                duplicates.add(name)
            globals_by_name[name] = int(row["address"], 16)
        for name in duplicates:
            del globals_by_name[name]
    result = {"_" + name: va for name, va in globals_by_name.items()}
    result.update({f"??_7{cls}@@6B@": va for cls, va in PROGRAM_TABLES.items()})
    result.update({f"??_7{cls}@@6B@": va for cls, (va, _) in PROCEDURE_TABLES.items()})
    result.update(FOLDED["proc_base"])
    result.update(FOLDED["procedure_lifetime"])
    result.update({name: va for name, (va, _) in SCANNER_TABLES.items()})
    result.update({
        "__except_list": 0,  # FS:[0]
        "_iplDeallocateHeader@4": 0x20083610,
        "_iplResize@28": 0x20083616,
        "_iplCreateImageHeader@56": 0x2008361C,
        "??1type_info@@UAE@XZ": 0x2008B99C,
        "??_7type_info@@6B@": 0x200957A8,
        "??_R0?AVtype_info@@@8": 0x200AE6D0,
        "??_R1A@?0A@A@type_info@@8": 0x200957E0,
        "??_R2type_info@@8": 0x200957F8,
        "??_R3type_info@@8": 0x20095800,
        "??_R4type_info@@6B@": 0x20095810,
        "??_R0PAX@8": 0x2009C088,
        "__CT??_R0PAX@84": 0x20095828,
        "__CT??_R0PAD@84": 0x20095848,
        "__CTA2PAD": 0x20095868,
        "__TI2PAD": 0x20095878,
        "__imp__ChangeDisplaySettingsA@8": 0x2008F15C,
        "___CxxFrameHandler": 0x2008B61C,
        "??_R0PAD@8": 0x2009C098,
        "??1OGLSmdVertex@@QAE@XZ": 0x2001CB10,
        "?BlendSmdBoneKeyFrames@OGLSmdAnimationResource@@QAEXPAUOGLSmdBoneTrack@@MHH@Z": 0x2001DDF0,
        "?UpdateSmdBoneHierarchyTransforms@OGLSmdModel@@QAEXPAUOGLSmdBoneLink@@PAM@Z": 0x200186E0,
        "_DAT_200ee778": 0x200EE778,
        "_DAT_200ee77c": 0x200EE77C,
        "_DAT_200ee780": 0x200EE780,
        "_SparksRunPatchedFilterVariantB": 0x2008E780,
        "_SparksRunPatchedFilterVariantA": 0x2008E8E0,
        "_g_abProcedureRgbaUploadBuffer": 0x200EEC88,
        "?ApplyWaterDropsToSimulationBuffers@OGLWaterProcedure@@QAEXXZ": 0x20003F70,
        "?ParseSettings@OGLWaterWarpProcedure@@UAEXPBD@Z": 0x20005370,
        "?BuildWaterPhongLookupTable@OGLWaterPhongProcedure@@QAEXXZ": 0x20005B60,
        "?ParseSettings@OGLWaterPhongProcedure@@UAEXPBD@Z": 0x20005CD0,
        "?ParseSettings@OGLSparksProcedure@@UAEXPBD@Z": 0x200078A0,
        "?UpdateSparkRecordsAndPixels@OGLSparksProcedure@@QAEXXZ": 0x20008290,
        "?ParseSettings@OGLGlassProcedure@@UAEXPBD@Z": 0x2000B750,
        "?ParseWaterDropDefinition@OGLWaterProcedure@@QAEHPAD0PAUOGLWaterDrop@@@Z": 0x20004B30,
        "?ParseAndAppendSparkDefinition@OGLSparksProcedure@@QAEHPAD0@Z": 0x20007350,
        "_DAT_2009ce28": 0x2009CE28,
        "_DAT_2009ce58": 0x2009CE58,
        "_DAT_2009cfe8": 0x2009CFE8,
        "_DAT_2009d030": 0x2009D030,
        "??1OGLTerrain@@UAE@XZ": 0x20023AE0,
        "_g_nTerrain_cull_counts": 0x2021468C,
        "_g_terrainTiles": 0x20214658,
        "_DAT_20214664": 0x20214664,
        "?BuildTerrainSectorTextureTile@OGLTerrainSector@@QAEXXZ": 0x20024A80,
        "?DeleteTerrainSectorDisplayLists@OGLTerrainSector@@QAEXXZ": 0x20078280,
        "_FreeProcedurePixelsIfNonNull": 0x200048C0,
        "_AllocateProcedurePixelsIfNonzero": 0x20004A90,
        "_RendererFreeIfNonNull": 0x200010A0,
        "_g_szTerrain_resource_path": 0x20542850,
        "?AppendSparkAtPosition@OGLSparksProcedure@@QAEXHH@Z": 0x200066F0,
        "_g_nSparkPreviousX": 0x200EE774,
        "_g_nSparkPreviousY": 0x200EE770,
        "_g_dwSparkPreviousLeft": 0x200EE76C,
        "_g_dwSparkPreviousRight": 0x200EE768,
        "_g_dwGlassAsmSavedEbp": 0x200EE750,
        "_g_dwGlassAsmSavedEsp": 0x200EE754,
        "_DAT_200ee75c": 0x200EE75C,
        "_DAT_200ee758": 0x200EE758,
        "??1OGLSmdTexCoord@@QAE@XZ": 0x2001CB10,
        "__CxxThrowException@8": 0x2008B630,
        "__ftol": 0x2008B636,
        "__CIpow": 0x2008B826,
        "__chkstk": 0x2008B680,
        "_exitBegin": 0x2057F530, "_exitEnd": 0x2057F52C,
        "_processCount": 0x2057F51C, "_adjustFdiv": 0x2057F524,
        "_rawDllMain": 0x2057F528,
        "___xc_a": 0x2009C000, "___xc_z": 0x2009C06C,
        "__imp___onexit": 0x2008F070, "__imp___adjust_fdiv": 0x2008F06C,
        "__imp__DisableThreadLibraryCalls@4": 0x2008F02C,
        "___dllonexit": 0x2008B9A2, "__initterm": 0x2008B9B4,
        "__except_handler3": 0x2008B9A8, "?terminate@@YAXXZ": 0x2008B9AE,
        "__imp__strncpy": 0x2008F0A0,
        "__imp__memmove": 0x2008F0A8,
        "__imp__toupper": 0x2008F0B4,
        "_g_aBuiltinNames": 0x200ADF00,
        "_g_aNameCrcTable": 0x200ADF98,
        "_g_aNameBuckets": 0x205670F0,
        "_g_nDuplicateNameIndex": 0x2056F0F0,
        "?entries@OGLInternedNameHandle@@2U?$OGLTArray@PAUOGLNameEntry@@@@A": 0x2056F0F8,
        "?freeList@OGLInternedNameHandle@@2U?$OGLTArray@H@@A": 0x2056F108,
        "??_L@YGXPAXIHP6EX0@Z1@Z": 0x2008B6AF,
        "??_M@YGXPAXIHP6EX0@Z@Z": 0x2008B731,
        "__imp__ceil": 0x2008F0AC,
        "__imp__fclose": 0x2008F0B8,
        "__imp___findfirst": 0x2008F0E8,
        "__imp___findnext": 0x2008F088,
        "__imp___findclose": 0x2008F0DC,
        "__imp__fread": 0x2008F0BC,
        "__imp__fwrite": 0x2008F0E0,
        "__imp__fopen": 0x2008F0C0,
        "_g_szImage_current_path": 0x2056F114,
        "_TIFFOpen": 0x2008B9F8,
        "_TIFFGetField": 0x2008B9F2,
        "__TIFFmalloc": 0x2008B9EC,
        "__imp__TIFFReadRGBAImage": 0x2008F204,
        "__TIFFfree": 0x2008B9E6,
        "_TIFFClose": 0x2008B9E0,
        "__setjmp3": 0x2008B990,
        "___CxxLongjmpUnwind@4": 0x2008B996,
        "_png_read_end": 0x2008BA10,
        "_png_read_image": 0x2008BA16,
        "_png_destroy_read_struct": 0x2008BA1C,
        "_png_get_rowbytes": 0x2008BA22,
        "_png_read_update_info": 0x2008BA28,
        "_png_set_packing": 0x2008BA2E,
        "_png_set_filler": 0x2008BA34,
        "_png_set_gamma": 0x2008BA3A,
        "_png_get_gAMA": 0x2008BA40,
        "_png_set_gray_to_rgb": 0x2008BA46,
        "_png_get_valid": 0x2008BA4C,
        "_png_set_expand": 0x2008BA52,
        "_png_set_strip_16": 0x2008BA58,
        "_png_get_IHDR": 0x2008BA5E,
        "_png_read_info": 0x2008BA64,
        "_png_set_read_fn": 0x2008BA6A,
        "_png_create_info_struct": 0x2008BA70,
        "_png_create_read_struct": 0x2008BA76,
        "_png_check_sig": 0x2008BA7C,
        "_png_error": 0x2008BA82,
        "_ijlInit@4": 0x2008BA0A,
        "_ijlRead@8": 0x2008BA04,
        "_ijlFree@4": 0x2008B9FE,
        "_g_targaBlue": 0x2056F2B8,
        "_g_targaRed": 0x2056F2BC,
        "_g_targaIndex": 0x2056F2C0,
        "_g_targaGreen": 0x2056F2C4,
        "_g_targaAlpha": 0x2057F2C8,
        "_g_targaRle": 0x2057F2D0,
        "_g_targaMapped": 0x2057F2D4,
        "_g_targaRemaining": 0x2057F2D8,
        "_g_targaRepeat": 0x2057F2DC,
        "_g_pcxPixels": 0x2057F2E0,
        "_g_pcxPalette": 0x2057F2E4,
        "_g_pcxIndices": 0x2057F2E8,
        "_g_pcxUsed": 0x2057F2EC,
        "_g_pcxColorCount": 0x2057F404,
        "_g_palette_color_index": 0x2057F498,
        "_g_blue_step_squared": 0x2057F4B0, "_g_blue_levels": 0x2057F4C4,
        "_g_blue_center": 0x2057F4C8, "_g_blue_initial_delta": 0x2057F50C,
        "_g_blue_min": 0x2057F4F4, "_g_blue_max": 0x2057F4A4,
        "_g_blue_start": 0x2057F500, "_g_blue_start_delta": 0x2057F484,
        "_g_red_step_squared": 0x2057F4DC, "_g_red_levels": 0x2057F4D4,
        "_g_red_center": 0x2057F4EC, "_g_red_stride": 0x2057F480,
        "_g_red_initial_delta": 0x2057F47C, "_g_red_delta": 0x2057F4F0,
        "_g_palette_center_distance": 0x2057F494,
        "_g_palette_center_grid": 0x2057F488, "_g_palette_center_map": 0x2057F508,
        "_g_red_distance": 0x2057F490, "_g_blue_distance": 0x2057F4A0,
        "_g_green_distance": 0x2057F4FC,
        "_g_red_grid": 0x2057F4B4, "_g_blue_grid": 0x2057F49C,
        "_g_green_grid": 0x2057F4E0,
        "_g_red_map": 0x2057F504, "_g_blue_map": 0x2057F510,
        "_g_green_map": 0x2057F4E8,
        "_g_green_step_squared": 0x2057F4E4, "_g_green_levels": 0x2057F514,
        "_g_green_center": 0x2057F518, "_g_green_initial_delta": 0x2057F4A8,
        "_g_green_max": 0x2057F4C0, "_g_green_start": 0x2057F4B8,
        "_g_green_min": 0x2057F48C, "_g_green_start_delta": 0x2057F4F8,
        "_g_green_delta": 0x2057F4AC, "_g_green_stride": 0x2057F4BC,
        "_DecomposeMatrixTransform": 0x20001130,
        "_g_sqrtMantissa": 0x200AE740,
        "_g_trigTables": 0x20214550,
        "_g_ddsCursor": 0x204BE3B8,
        "_g_glFogMode": 0x200A6674,
        "__imp__SwapBuffers@4": 0x2008F018,
        "__imp__fflush": 0x2008F130,
        "?RenderGlobalSunFlareElements@OGLRenderer@@QAEXPAUOGLSystemFlare@@@Z": 0x20071D40,
        "?OccludeAndQueueSceneObjects@OGLRenderer@@QAEXXZ": 0x20047CA0,
        "?RenderQueuedBillboardsAndBeamQuads@OGLRenderer@@QAEXXZ": 0x20046CA0,
        "_BeginEffectorRenderBuffers": 0x2006F980,
        "?RenderSortedSurfaceRange@OGLRenderer@@QAEXHH@Z": 0x200747D0,
        "_g_glFogDensity": 0x204BDEE8,
        "_g_model_counters": 0x2017EAD8,
        "_g_vDeform_center": 0x205427C8,
        "?BuildSmdSkinnedBoneVertices@OGLSmdShadowElement@@QAEPAXPAUOGLSmdModel@@PAUOGLSmdBone@@@Z": 0x200194F0,
        "_g_client_polygon_counters": 0x202146A0,
        "_g_particle_counters": 0x203C0718,
        "?ComputeSpritePositionAndColor@OGLPolyBlendSelf@@QAEHPAXPAM1@Z": 0x2002F6D0,
        "?EmitSpriteQuadVertices@OGLPolyBlendSelf@@QAEXPAXPAMI1@Z": 0x2002F950,
        "_DAT_20214668": 0x20214668,
        "_DAT_203c06e0": 0x203C06E0,
        "_DAT_203c0748": 0x203C0748,
        "_DAT_203c0760": 0x203C0760,
        "_DAT_204bd5e4": 0x204BD5E4,
        "_g_ddsReader": 0x20552E9C,
        "_g_ddsDecoded": 0x20552F10,
        "_g_ddsAlpha": 0x20552F3C,
        "_DecodeDdsMipLevels": 0x20082600,
        "_calloc": 0x2008B980,
        "??_7OGLSmdModel@@6B@": 0x2008FBE0,
        "?PrepareSmdBoneGeometry@OGLSmdModel@@QAEXXZ": 0x20017D00,
        "?UpdateAndQueueSmdModel@OGLSmdModel@@QAEXPAU1@@Z": 0x2001AC40,
        "_g_nDisable_smd_lod_and_cull": 0x204B95C0,
        "?CullAndQueueInlineBrushModel@OGLSmdModel@@UAEXXZ": 0x2001B260,
        "?GetSmdBoneWorldPosition@OGLSmdModel@@UAEXHPADPAM@Z": 0x2001B9C0,
        "?TraceAgainstAnimatedSmdBoneBounds@OGLSmdModel@@UAEHPAXPAUOGLTraceResult@@PAUOGLTraceQuery@@0@Z": 0x2001BCF0,
        "_DAT_2009cdb8": 0x2009CDB8,
        "??1OGLEffector@@QAE@XZ": 0x20036090,
        "?CopyEffectorDeep@OGLEffector@@QAEPAU1@PAU1@@Z": 0x200362B0,
        "??_7OGLEffector@@6B@": 0x20090658,
        "_CreateTextureFromImageObject": 0x2007F9E0,
        "?EffectorFindOrCreate@OGLEffectorManager@@QAEPAUOGLEffector@@PADHHI@Z": 0x200391B0,
        "?FinalizeEffectorRenderLayers@OGLEffectorManager@@QAEXPAUOGLEffector@@@Z": 0x200371C0,
        "??_7OGLLightFlareElement@@6B@": 0x20090668,
        "??_7OGLLightFlareInstance@@6B@": 0x200900EC,
        "??_7OGLClientEffect@@6B@": 0x2008F878,
        "?GroupRenderSurfacesByKeyAndEntity@OGLLeadPortalRenderer@@QAEXPAUOGLLeadPortalEntry@@PAHPAUOGLLeadPortalGroup@@@Z": 0x2004B2F0,
        "??0SprayData@OGLParticleSprayElem@@QAE@XZ": 0x2002F230,
        "?InitializeParticleSprayDefaults@OGLParticleSprayElem@@QAEHPAUOGLParticleSprayData@@@Z": 0x2002C9A0,
        "??0OGLTerrainElem@@QAE@XZ": 0x20023D60,
        "??0OGLProceduralBranchElem@@QAE@XZ": 0x20022980,
        "??0OGLBaseElem64@@QAE@XZ": 0x2004CA00,
        "??_7OGLPolyBlendElem@@6B@": 0x20090728,
        "??_7OGLAnimPolyBlendElem@@6B@": 0x200906E8,
        "??_7OGLParticleSprayElem@@6B@": 0x20090248,
        "??_7OGLSkyZoneElem@@6B@": 0x200906A8,
        "??_7OGLParticleSpray@@6B@": 0x20090248,
        "??_7OGLStripMesh@@6B@": 0x2008FD40,
        "??_7OGLProceduralBranchDetailMesh@@6B@": 0x2008FD80,
        "??_7OGLProceduralBranch@@6B@": 0x2008FDE4,
        "_DAT_20214528": 0x20214528,
        "_DAT_205427d4": 0x205427D4,
        "_BeginEffectorRenderBuffersWithLightmap": 0x2006FBC0,
        "??0Secondary@OGLParticleSprayData@@QAE@XZ": 0x2002F230,
        "??_7OGLModelBase@@6B@": 0x2008F784,
        "??_7OGLSmmModel@@6B@": 0x2008F810,
        "??_7OGLBspModel@@6B@": 0x2008F9C8,
        "??_7OGLSmmMeshRenderElement@@6B@": 0x2008F8B8,
        "?LoadModel@OGLSmmModel@@UAEXXZ": 0x2000C910,
        "?Slot04@OGLSmmMeshRenderElement@@UAEXXZ": 0x2000D5F0,
        "??_7OGLFaceRenderElement@@6B@": 0x2008FAB0,
        "??_7OGLCurveRenderElement@@6B@": 0x2009008C,
        "?Slot04@OGLFaceRenderElement@@UAEXXZ": 0x200314F0,
        "?Slot04@OGLCurveRenderElement@@UAEXXZ": 0x2002B380,
        "??_7OGLWorldModelRenderElement@@6B@": 0x2008FA70,
        "??_7OGLTerrain@@6B@": 0x2008FF1C,
        "??_7OGLSkyZoneRenderElement@@6B@": 0x200906A8,
        "?Slot04@OGLWorldModelRenderElement@@UAEXXZ": 0x20032350,
        "?ResolveBspSurfaceMaterials@OGLBspModel@@QAEXXZ": 0x20012600,
        "?LoadBspSurfaces@OGLBspModel@@QAEXXZ": 0x20010D30,
        "??_7OGLInlineBrushModel@@6B@": 0x2008F71C,
        "_g_sPatchBestContactPlane": 0x2049C780,
        "?EffectorCompileParams@OGLEffectorManager@@QAEHPAUOGLEffector@@PAD@Z": 0x2003AB10,
        "?EffectorCompileLayer@OGLEffectorManager@@QAEHPAUOGLEffector@@HPADPAUOGLEffectorLayer@@@Z": 0x2003CED0,
        "?CreateClientEffectRenderElement@OGLEffectorManager@@QAEXPAUOGLEffector@@PAD1@Z": 0x2003FE70,
        "_DAT_200a6ed0": 0x200A6ED0,
        "_DAT_200a6ee8": 0x200A6EE8,
        "@FreeRendererDynamicArray@4": 0x20013200,
        "_g_trigUsers": 0x20214554,
        "_g_sinTable": 0x20214558,
        "_g_inverseSqrt": 0x2021455C,
        "__imp__div": 0x2008F0D0,
        "??_7OGLRendererBase@@6B@": 0x20094F74,
        "??_7OGLRenderer@@6B@": 0x200950D0,
        "__purecall": 0x2008B832,
        "__imp___putenv": 0x2008F05C,
        "??_7CLightOGL@@6B@": 0x20095650,
        "__imp__GetLastError@0": 0x2008F028,
        "__imp__strncmp": 0x2008F100,
        "__imp___iob": 0x2008F114,
        "__imp__realloc": 0x2008F044,
        "_g_combinerScanner": 0x204BD610,
        "_g_textureScanner": 0x204BDE40,
        "__imp__fprintf": 0x2008F0CC,
        "__imp__exit": 0x2008F110,
        "_ParseNvRegisterCombinerScript": 0x2004F330,
        "_ParseNvTextureShaderScript": 0x200521B0,
        "_EffectorDrawCb_20072800": 0x20072800,
        "_EffectorDrawCb_20072930": 0x20072930,
        "_EffectorDrawCb_20073b10": 0x20073B10,
        "_DrawEffectorLayerIndexedStrips": 0x20072600,
        "_DrawEffectorLayerIndexedTriangles": 0x200726F0,
        "?OpenGLRenderBumpMappedSurface@OGLRenderer@@QAEXPAUOGLEffectorLayer@@@Z": 0x20075580,
        "_GenerateFogVertexTexcoords": 0x20044670,
        "_DAT_20542594": 0x20542594,
        "_g_bStage_vertex_alpha_zero": 0x204FF550,
        "_g_bBatch_single_pass_arrays_bound": 0x204FF4B4,
        "_g_pCurrent_batch_fog_volume": 0x204FF558,
        "_g_pCurrent_batch_effector": 0x204FF488,
        "__imp__GetDesktopWindow@0": 0x2008F150,
        "__imp__GetDC@4": 0x2008F158,
        "__imp__ReleaseDC@8": 0x2008F154,
        "__imp__GetDeviceGammaRamp@8": 0x2008F014,
        "__imp__SetDeviceGammaRamp@8": 0x2008F010,
        "_g_pfnSet_cvar_string": 0x205428B0,
        "_g_pfnCvar_find": 0x205428AC,
        "?SetWindowsDisplayModeAndCreateWindow@OGLVideoModeRenderer@@QAEHHHH@Z": 0x2007A720,
        "_DAT_20214670": 0x20214670,
        "?ParseEffectorOrientIndices@OGLPolyBlendParams@@QAEXPAUOGLEffector@@PAHPAPAUOGLSpriteOrientBasis@@PAD@Z": 0x20030B70,
        "?DrawTerrainChunkLodHeightAlphaStitched@OGLTerrainSectorDraw@@QAEXXZ": 0x200782C0,
        "?DrawTerrainChunkLodWithStitchedEdges@OGLTerrainSectorDraw@@QAEXXZ": 0x200772E0,
        "?InitializeWindowsOpenGLContext@OGLWindowCreateRenderer@@QAEHXZ": 0x2005AEA0,
        "__imp__AdjustWindowRect@12": 0x2008F170,
        "__imp__CreateWindowExA@48": 0x2008F180,
        "__imp__GetStockObject@4": 0x2008F00C,
        "__imp__ChoosePixelFormat@8": 0x2008F004,
        "__imp__SetPixelFormat@12": 0x2008F000,
        "__imp__DescribePixelFormat@16": 0x2008F01C,
        "__imp__LoadCursorA@8": 0x2008F174,
        "__imp__LoadIconA@8": 0x2008F164,
        "__imp__RegisterClassA@4": 0x2008F178,
        "__imp__SetFocus@4": 0x2008F188,
        "__imp__SetForegroundWindow@4": 0x2008F14C,
        "__imp__ShowWindow@8": 0x2008F184,
        "__imp__UpdateWindow@4": 0x2008F17C,
        "__imp__fgets": 0x2008F0D4,
        "_CopyPathBeforeExtensionLikeDot": 0x20041D50,
        "_AppendExtensionIfMissing": 0x20041D90,
        "_g_nSaved_texture_registry_count": 0x20542890,
        "_DAT_20552e74": 0x20552E74,
        "_DAT_204b8e8c": 0x204B8E8C,
        "_DAT_2021469c": 0x2021469C,
        "_g_adwFreeResZeroBlock": 0x204B8EC0,
        "_g_nFreeRes_205427a8": 0x205427A8,
        "_g_nFreeRes_2054288c": 0x2054288C,
        "_g_pFreeRes_20542888": 0x20542888,
        "?ReleaseTextureRegistryResourcesM@OGLRendererCR@@QAEXXZ": 0x2007C2D0,
        "_g_nSpecial_non_gl_mode": 0x205428A0,
        "_ScaleByteNormal": 0x2054A934,
        "_ScaleByteBrighten": 0x205428B4,
        "?InitializeWindowsOpenGLRenderer@OGLWindowOpenRenderer@@QAEHPBD@Z": 0x2007B610,
        "?EffectorsInitializeDefaultsAndSystemScripts@OGLEffectorManager@@QAEXXZ": 0x20036B50,
        "_CreateOrUpdateTextureFromPixels": 0x2007D6A0,
        "_LoadTextureFromArchiveOrImage": 0x2007E450,
        "_LoadIndexedTextureFromArchive": 0x2007EE90,
        "_g_apImage_extensions": 0x200AC838,
        "_LoadImageFromFilePath": 0x200866D0,
        "_DownsampleRgbaTextureAndFreeSource": 0x2006C0A0,
        "_g_sCREPolyBlend_vtable": 0x20090728,
        "_g_sCREAnimPolyBlend_vtable": 0x200906E8,
        "_g_nRender_frame_counter": 0x204BD5D4,
        "?CollectVisibleTerrainNodeSectors@OGLTerrain@@QAEXPAUOGLTerrainSpatialNode@@@Z": 0x200267F0,
        "?RenderVisibleTerrainChunks@OGLTerrain@@QAEXXZ": 0x20079850,
        "?BuildTerrainSpatialNodesRecursive@OGLTerrain@@QAEHHPAM0@Z": 0x20025920,
        "?LinkTerrainSectorToSpatialNode@OGLTerrainSector@@QAEXXZ": 0x20025100,
        "?InitializeTerrainSectorFromHeightMap@OGLTerrainSector@@QAEXHHPAUOGLTerrain@@@Z": 0x200251A0,
        "??0OGLSectorLink@@QAE@XZ": 0x20046860,
        "@BuildTerrainSectorCollisionPlanes@4": 0x20026F80,
        "?TraceTerrainSectorPlanesCached@OGLTerrainSector@@QAEHPAUOGLTerrainTraceWork@@PAM1PAUOGLTraceResult@@@Z": 0x20027920,
        "?LoadAndSmoothTerrainMaps@OGLTerrain@@QAEHXZ": 0x200244F0,
        "_g_terrain_contact_plane": 0x20214560,
        "_g_aTerrain_clip_planes": 0x202145C0,
        "_g_aTerrain_clipped_end": 0x20214638,
        "_g_aTerrain_clipped_start": 0x20214644,
        "_g_bTerrain_clip_valid": 0x20214650,
        "_DAT_20214578": 0x20214578,
        "?BuildPortalViewState@OGLPortalRenderer@@QAEHPAUOGLPortalGroup@@HPAUOGLViewState@@1@Z": 0x2004AED0,
        "?SetObjectTransformAndLocalView@OGLPortalRenderer@@QAEXPAM0@Z": 0x20047770,
        "_g_pBatch_vertex_write_ptr": 0x204FF4A4,
        "_g_render_batch_vertex_count": 0x204FF4B0,
        "_g_render_batch_index_count": 0x204FF4AC,
        "_g_render_batch_indices": 0x204FF4A8,
        "_g_batch_vertex_format_flags": 0x204FF590,
        "_g_batch_separate_color_array": 0x204FF58C,
        "_g_batch_separate_uv_array": 0x204FF580,
        "_g_batch_color_field_offset": 0x204FF49C,
        "_g_batch_vertex_stride": 0x204FF494,
        "_g_render_buffer_vertex_limit": 0x2054259C,
        "_g_render_buffer_triangle_limit": 0x205425A0,
        "_g_anim_poly_blend_layer": 0x205427A4,
        "_g_nScript_color_bgr_swap": 0x204BD600,
        "_DAT_202fa6c4": 0x202FA6C4,
        "_DAT_202fa6c8": 0x202FA6C8,
        "_DAT_202fa6cc": 0x202FA6CC,
        "_g_aEntity_world_matrix": 0x2021444C,
        "_g_nUpdate_bone_matrices": 0x2021448C,
        "_g_nApply_entity_world_matrix": 0x20214490,
        "_g_aVar_fences": 0x204FF4C8,
        "_g_bump_tangent_vectors": 0x204FF560,
        "_g_nVar_fence_count": 0x204FF4BC,
        "_g_nBatch_flag_204ff4b8": 0x204FF4B8,
        "_g_nBatch_reset_204ff554": 0x204FF554,
        "_g_nBatch_reset_20542594": 0x20542594,
        "_g_nBatch_reset_205427d4": 0x205427D4,
        "_g_nBatch_var_flag_90": 0x204FF490,
        "_g_nDefault_batch_color_offset": 0x200AB42C,
        "_g_nDefault_batch_uv_offset": 0x200AB430,
        "_g_nDefault_batch_vertex_stride": 0x200AB428,
        "_g_ppScene_entities_204be388": 0x204BE388,
        "_g_aModelview_matrix_204bdf68": 0x204BDF68,
        "_DrawEffectorLayerIndexedTriangles": 0x200726F0,
        "_WriteRendererLogIfEnabled": 0x2004CA30,
        "_g_aSkybox_axis_table": 0x200AB434,
        "_g_aPatch_planes": 0x20440778,
        "_g_aPatch_facets": 0x2044C780,
        "_g_aVec3_zero": 0x200EE744,
        "?ClipWindingAgainstPlane@CCurvWorld@@QAEXPAPAUOGLWinding@@PAMMM@Z": 0x20035BD0,
        "_g_pfnActive_LogWglSetDeviceGammaRamp3DFX": 0x204BE5A0,
        "_g_dwStencil_shadow_probe_flags": 0x204BDEE4,
        "_g_nStencil_shadow_probe_count": 0x204BDEE0,
        "_DAT_205428a4": 0x205428A4,
        "_FreeNvidiaRenderBuffers": 0x20055D00,
        "__imp__GetDesktopWindow@0": 0x2008F150,
        "__imp__GetDC@4": 0x2008F158,
        "__imp__SetDeviceGammaRamp@8": 0x2008F010,
        "__imp___strtime": 0x2008F12C,
        "__imp___strdate": 0x2008F128,
        "__imp__fprintf": 0x2008F0CC,
        "__imp__fclose": 0x2008F0B8,
        "__imp__sscanf": 0x2008F0DC,
        "??ROGLByteArrBase@@QAEAAEH@Z": 0x20028B70,
        "??ROGLByteArrBase@@QBEABEH@Z": 0x20028C70,
        "??1OGLByteArrBase@@QAE@XZ": 0x20028AC0,
        "??1OGLBS@@QAE@XZ": 0x20025B80,
        "??1OGLBA@@QAE@XZ": 0x20028AC0,
        # Terrain unwind entries call the out-of-line byte_array_destroy.cpp
        # implementation. The inline copy emitted in terrain_dtor is discarded.
        "??1OGLMapName@@QAE@XZ": 0x20025AC0,
        "?ClearByteArrayAndReserve@OGLBA@@QAEXH@Z": 0x20028D70,
        "?RemoveByteArrayRange@OGLBA@@QAEXHH@Z": 0x20028E90,
        "_g_szWindow_class_name": 0x200ABAF8,
        "__imp__DestroyWindow@4": 0x2008F148,
        "__imp__UnregisterClassA@8": 0x2008F160,
        "_g_textureFilters": 0x200AC868,
        "_s_fontNames": 0x200A421C,
        "?UpdateLightmapTextureStyles@CLightOGL@@UAEHPAUOGLTextureInfo@@@Z": 0x2005FBE0,
        "__imp__timeGetTime@0": 0x2008F190,
        "__imp__srand": 0x2008F108,
        "_g_aNormalTable": 0x2009C0DC,
        "_g_aIdentity4x4": 0x2009C874,
        "_g_curveNeighbors": 0x200A58C0,
        "_BuildPaletteByHistogramBoxSplitting": 0x20086B60,
        "_DitherPixelsToQuantizedPalette": 0x20088290,
        "_g_aWave_sawtooth_table": 0x204B1944,
        "_g_aWave_inv_sawtooth_table": 0x204B0944,
        "_g_aWave_square_table": 0x204B3944,
        "_g_aWave_triangle_table": 0x204B2944,
        "_g_aWave_hill_table": 0x204AF944,
        "_g_aWave_cos_table": 0x204B4944,
        "_g_aRandomByte": 0x204AF444,
        "_g_aRandomSigned": 0x204AF544,
        "_g_shaderDispatch": 0x204FF3F8,
        "_g_defaultShaderDispatch": 0x200AB368,
        "_g_flSpecular_pow_exponent": globals_by_name["g_cvar_r_Shininess"] + 12,
        "_g_dwRenderFrameFlags": 0x204BE374,
        "_g_pActiveDlights": 0x204BE398,
        "_g_aFog_table": 0x204AF044,
        "_g_cvar_r_FogNoTess_value": globals_by_name["g_cvar_r_FogNoTess"] + 16,
        "_g_cvar_r_WaveScale_value": globals_by_name["g_cvar_r_WaveScale"] + 12,
        "__imp__rand": 0x2008F0A4,
        "__imp__sprintf": 0x2008F09C,
        "?procedures@OGLProcedureRegistry@@2U?$OGLTArray@PAUOGLTextureProcedure@@@@A": 0x2012EC90,
        "?g_modelRegistry@@3U?$OGLTArray@PAUOGLModelBase@@@@A": 0x2017E900,
        "_g_aRenderBatches": 0x2017EC48,
        "?registry@OGLSmdAnimationResource@@2U?$OGLTArray@PAUOGLSmdAnimationResource@@@@A": 0x202144C0,
        "?g_proceduralRandom@@3UOGLProceduralRandom@@A": 0x20214520,
        "?g_randomMultiplier@@3NB": 0x2008FDC0,
        "?g_randomModulus@@3NB": 0x2008FDC8,
        "?g_terrainTiles@@3U?$OGLTArray@PAUOGLTerrainTextureTile@@@@A": 0x20214658,
        "?queue@OGLQueuedFan3D@@2PAU1@A": 0x202146B8,
        "?queue@OGLQueuedFan2D@@2PAU1@A": 0x202FA6D8,
        "?g_effectorRegistry@@3U?$OGLTArray@PAUOGLEffector@@@@A": 0x2049EC08,
        "_g_pEffector_2049ec1c": 0x2049EC1C,
        "?list@OGLSystemFlare@@2U?$OGLTArray@PAUOGLSystemFlare@@@@A": 0x2049CBE8,
        "?materials@OGLLightMaterial@@2U?$OGLTArray@UOGLLightMaterial@@@@A": 0x204B8E98,
        "?g_bspSurfaceLoader@@3UOGLBspSurfaceLoader@@A": 0x204BD60C,
        "?g_combinerErrors@@3UOGLCombinerErrorList@@A": 0x204BDEB8,
        "?g_defaultClearColor@@3UOGLColorRGBA@@A": 0x204BDEF8,
        "?registry@OGLPixelShader@@2U?$OGLTArray@PAUOGLPixelShader@@@@A": 0x204FF3C0,
        "?registry@OGLVertexProgram@@2U?$OGLTArray@PAUOGLVertexProgram@@@@A": 0x20552E80,
        "??_B?1???instance@?$OGLImageStatics@UOGLImageLifetime@@@@$D@@9@51": 0x2057F520,
        "__imp__floor": 0x2008F0B0,
        "__imp__malloc": 0x2008F118,
        "__imp__free": 0x2008F048,
        "__imp___strdup": 0x2008F058,
        "_RunPatchedWaterKernelEvenFrame": 0x2008E35F,
        "_RunPatchedWaterKernelOddFrame": 0x2008E708,
        "??_7OGLRenderElementBase@@6B@": 0x2008F878,
        "__imp__FreeLibrary@4": 0x2008F030,
        "__imp__LoadLibraryA@4": 0x2008F034,
        "__imp__GetProcAddress@8": 0x2008F038,
        "__imp__vsprintf": 0x2008F040,
        "__imp__ftell": 0x2008F04C,
        "__imp___stricmp": 0x2008F050,
        "__imp___strlwr": 0x2008F060,
        "__imp__fseek": 0x2008F054,
        "__imp__strchr": 0x2008F0C4,
        "__imp___strnicmp": 0x2008F120,
        "__imp__sscanf": 0x2008F0C8,
        "__imp__strstr": 0x2008F0F0,
        "__imp__strtok": 0x2008F0F4,
        "__imp__isdigit": 0x2008F0EC,
        "__imp__strtol": 0x2008F0F8,
        "__imp___splitpath": 0x2008F0FC,
        "__imp__vfprintf": 0x2008F104,
        "__imp__isalpha": 0x2008F11C,
        "_g_shared_string_buffer": 0x2049EC44,
        "?g_aNamed_colors@@3PAUOGLNamedColor@@A": globals_by_name["g_aNamed_colors"],
        "_g_bHasExtGL": globals_by_name["g_bHasExtGL_CORE"],
    })
    result.update(FOLDED["element_base"])
    result.update(FOLDED["branch_params"])
    result.update(FOLDED["flare_depth"])
    result.update(FOLDED["model_base"])
    result.update(FOLDED["smm_lifetime"])
    for i, (cls, ctor) in enumerate(IMAGE_CLASSES):
        result[f"??_7{cls}@@6B@"] = 0x20095780 + i * 4
        if i:
            result[f"??0{cls}@@QAE@PAEH@Z"] = ctor
    for unit in config["units"]:
        for fn in unit["functions"]:
            symbol = fn.get("symbol", fn["name"])
            if not symbol.startswith(("?", "_", "@")):
                symbol = "_" + symbol
            if not symbol.startswith("_$E"):
                result[symbol] = int(fn["va"], 16)

    # The Ghidra export uses the actual GL/GDI name. The source distinguishes
    # the active and saved pointers with the corresponding logging wrapper.
    registry = (DECOMP_ROOT / "include/ogl_driver.inc").read_text()
    slots = re.findall(r"^OGL_PROC\(\w+, (\w+), (\w+)\)", registry, re.M)
    if len(set(slots)) != 500:
        raise ValueError("Unexpected GL procedure inventory")
    for name, wrapper in slots:
        suffix = name[0].upper() + name[1:]
        result["_g_pfn_" + wrapper] = globals_by_name["g_pfn" + suffix]
        aliases = ("g_pfnActive" + suffix, "g_p" + suffix, "p" + name, "g_" + name)
        active = [globals_by_name[n] for n in aliases if n in globals_by_name]
        if len(active) != 1:
            raise ValueError(f"{name}: ambiguous or missing active slot: {active}")
        result["_g_pfnActive_" + wrapper] = active[0]
    return result


def empty_string_va(obj, index):
    # VC6 emits the empty string as a zero-initialized COMDAT. This byte
    # lives in the virtual tail of .data and has no corresponding file byte.
    sections, symbols = obj
    name, sec, value = symbols[index]
    if (name != "??_C@_00A@?$AA@" or value or sec <= 0 or sections[sec] != (b"", [])
            or (".bss", sec, 0) not in symbols.values()):
        raise ValueError(f"Invalid empty string COMDAT: {name}")
    return 0x2021469C


def read_coff(path, weak=None):
    """Keep section-relative offsets; many VC6 COMDATs share a section name."""
    data = path.read_bytes()
    machine, count, _, symtab, nsyms, optional, _ = struct.unpack_from("<HHIIIHH", data)
    if machine != 0x14C or optional:
        raise ValueError(f"{path}: expected an i386 COFF object")
    sections = {}
    for index in range(count):
        size, start, rel, _, nrel = struct.unpack_from("<IIIIH", data, 20 + 40 * index + 16)
        records = [struct.unpack_from("<IIH", data, rel + 10 * j) for j in range(nrel)]
        sections[index + 1] = (data[start:start + size] if start else b"", records)
    symbols = {}
    index = 0
    while index < nsyms:
        pos = symtab + 18 * index
        name, value, section, _, storage, aux = struct.unpack_from("<8sIhHBB", data, pos)
        if weak is not None and storage == 105 and aux == 1:
            weak[index] = struct.unpack_from("<II", data, pos + 18)
        if name[:4] == bytes(4):
            pos = symtab + 18 * nsyms + int.from_bytes(name[4:], "little")
            name = data[pos:data.index(0, pos)]
        symbols[index] = (name.rstrip(b"\0").decode("ascii"), section, value)
        index += 1 + aux
    return sections, symbols


def image_vtables(obj, weak, known, image, base):
    """VC6 emits one slot per image class, with a weak deleting destructor."""
    sections, symbols = obj
    for cls, _ in IMAGE_CLASSES:
        table = f"??_7{cls}@@6B@"
        (sec,) = [s for n, s, v in symbols.values() if n == table and s > 0 and not v]
        data, records = sections[sec]
        if data != bytes(4) or len(records) != 1:
            raise ValueError(f"{table}: unexpected vtable layout")
        pos, index, kind = records[0]
        fallback, search = weak.get(index, (None, None))
        # IMAGE_WEAK_EXTERN_SEARCH_LIBRARY: no vector implementation here.
        if (pos or kind != 6 or search != 2 or fallback not in symbols
                or symbols[index] != (f"??_E{cls}@@UAEPAXI@Z", 0, 0)
                or symbols[fallback] != (f"??_G{cls}@@UAEPAXI@Z", 0, 0)):
            raise ValueError(f"{table}: invalid destructor relocation or weak alias")
        address = known[table] - base
        slot = struct.pack("<I", known[symbols[fallback][0]])
        if address < 0 or image[address:address + 4] != slot:
            raise ValueError(f"{table}: deleting destructor mismatch")
    return 4 * len(IMAGE_CLASSES)


def verify_vtable(obj, name, slots, known, image, base, weak=None):
    """Relocate a function-pointer table in slot order, resolving VC6 destructors."""
    sections, symbols = obj
    (section,) = [sec for n, sec, val in symbols.values() if n == name and sec > 0 and not val]
    data, records = sections[section]
    if data != bytes(4 * slots) or len(records) != slots:
        raise ValueError(f"{name}: invalid vtable size or addends")
    offset = known[name] - base
    for i, (pos, ref, kind) in enumerate(sorted(records)):
        target = symbols[ref][0]
        if target.startswith("??_E"):
            fallback, search = (weak or {}).get(ref, (None, None))
            if (search != 2 or fallback not in symbols
                    or symbols[fallback][0] != "??_G" + target[4:]):
                raise ValueError(f"{name}: invalid slot {i} destructor alias")
            target = symbols[fallback][0]
        if pos != 4 * i or kind != 6 or target not in known:
            raise ValueError(f"{name}: invalid slot {i} relocation")
        if offset < 0 or image[offset + pos:offset + pos + 4] != struct.pack("<I", known[target]):
            raise ValueError(f"{name}: incorrect slot {i} target")
    return len(data)


def renderer_addresses(obj, known):
    """Resolve unimplemented methods by name, independently of COFF slot order."""
    inventory = {}
    with (DECOMP_ROOT.parent / "progress/RendOGL-vtables.csv").open(newline="") as stream:
        for row in csv.DictReader(stream):
            if row["table"] not in ("20094f74", "200950d0"):
                continue
            method = row["function"].split("::")[-1]
            va = int(row["target"], 16)
            if inventory.setdefault(method, va) != va:
                raise ValueError(f"Ambiguous renderer method {method}")
    resolved = known.copy()
    for symbol, _, _ in obj[1].values():
        match = re.match(r"^\?(\w+)@OGLRenderer(?:Base)?@@UAE", symbol)
        if match and match[1] in inventory:
            resolved.setdefault(symbol, inventory[match[1]])
    return resolved


def renderer_vtables(obj, weak, known, image, base):
    resolved = renderer_addresses(obj, known)
    return sum(verify_vtable(obj, f"??_7{cls}@@6B@", 87, resolved, image, base, weak)
               for cls in ("OGLRendererBase", "OGLRenderer"))


def verify_cvars(obj, known, image, base):
    """Compare both descriptor ranges and the two string pointers per record."""
    addresses = [start + 40 * i for start, count in ((0x200A4358, 82), (0x200A5E88, 49))
                 for i in range(count)]
    expected = sorted((va, name) for name, va in known.items()
                      if name.startswith("_g_cvar_") and va in addresses)
    if [va for va, _ in expected] != addresses:
        raise ValueError("Unexpected console variable inventory")
    return verify_descriptors(obj, expected, image, base)


def verify_descriptors(obj, expected, image, base):
    sections, symbols = obj
    locations = [(name, sec, pos) for name, sec, pos in symbols.values()
                 if name.startswith("_g_cvar_") and sec > 0]
    if len(locations) != len(expected) or len({sec for _, sec, _ in locations}) != 1:
        raise ValueError("Unexpected console variable definitions")
    data, records = sections[locations[0][1]]
    refs = {pos: ref for pos, ref, kind in records if kind == 6}
    if len(data) != 40 * len(expected) or len(records) != len(refs) or len(refs) != 2 * len(expected):
        raise ValueError("Unexpected console variable data or relocation count")
    for i, ((va, name), (actual, _, start)) in enumerate(
            zip(expected, sorted(locations, key=lambda x: x[2]))):
        off = va - base
        if (start != i * 40 or name != actual or off < 0 or data[start:start+8] != bytes(8)
                or data[start+8:start+40] != image[off+8:off+40]):
            raise ValueError(f"{name}: descriptor mismatch")
        for field in (0, 4):
            ref = refs.get(start + field)
            if ref not in symbols or not symbols[ref][0].startswith("??_C@"):
                raise ValueError(f"{name}: missing string relocation")
            _, section, pos = symbols[ref]
            literal = sections[section][0]
            text = literal[pos:literal.index(0, pos) + 1]
            address = struct.unpack_from("<I", image, off + field)[0] - base
            if address < 0 or image[address:address + len(text)] != text:
                raise ValueError(f"{name}: incorrect string at +{field}")
    return len(data)


def verify_script_data(obj, tables, image, base, sites):
    """Check token IDs, literal pointers, array offsets and null terminators."""
    sections, symbols = obj
    address = tables[0][0]
    section = None
    length = 0
    pointers = []
    for va, count in tables:
        name = f"_DAT_{va:08x}"
        matches = [(s, pos) for n, s, pos in symbols.values() if n == name and s > 0]
        if len(matches) != 1 or va != address + length:
            raise ValueError(f"{name}: missing or noncontiguous script data")
        sec, start = matches[0]
        if start != length or (section is not None and sec != section):
            raise ValueError(f"{name}: incorrect script data placement")
        section = sec
        if count is None:
            pointers.append(start)
            length += 4
        else:
            pointers.extend(start + 8 * i + 4 for i in range(count))
            length += 8 * (count + 1)
    data, records = sections[section]
    if len(data) != length or [p for p, _, _ in sorted(records)] != pointers:
        raise ValueError(f"{address:#x}: unexpected script data layout")
    for pos, ref, kind in records:
        symbol, sec, _ = symbols[ref]
        if kind != 6 or sec <= 0 or not symbol.startswith("??_C@") or data[pos:pos+4] != bytes(4):
            raise ValueError(f"{address+pos:#x}: expected a script string pointer")
    # Use the same literal and HIGHLOW checks as the code sections.
    fn = {"name": f"_DAT_{address:08x}", "va": hex(address), "end_va": hex(address + length)}
    return verify(fn, obj, {}, image, base, sites)[0]


def verify_texture_filters(obj, known, image, base):
    """Validate all six name pointers and the minification/magnification enum pairs."""
    sections, symbols = obj
    name = "_g_textureFilters"
    (section,) = [sec for symbol, sec, pos in symbols.values() if symbol == name and sec > 0 and not pos]
    data, records = sections[section]
    start = known[name] - base
    if len(data) != 72 or len(records) != 6 or start < 0 or start + 72 > len(image):
        raise ValueError("Invalid texture filter table layout")
    for i, (pos, ref, kind) in enumerate(sorted(records)):
        if (pos != 12 * i or kind != 6 or data[pos:pos+4] != bytes(4)
                or data[pos+4:pos+12] != image[start+pos+4:start+pos+12]):
            raise ValueError(f"Texture filter {i}: invalid record or relocation")
        symbol, sec, offset = symbols[ref]
        if not symbol.startswith("??_C@") or sec <= 0:
            raise ValueError(f"Texture filter {i}: expected a string")
        literal = sections[sec][0]
        text = literal[offset:literal.index(0, offset) + 1]
        target = struct.unpack_from("<I", image, start + pos)[0] - base
        if target < 0 or image[target:target + len(text)] != text:
            raise ValueError(f"Texture filter {i}: incorrect name")
    return len(data)


def verify_export(image, base, known, definition):
    """The pinned PE32 has one named export and a file-aligned .rdata RVA."""
    pe, = struct.unpack_from("<I", image, 0x3c)
    directory, = struct.unpack_from("<I", image, pe + 24 + 96)
    dll, ordinal, count, named, funcs, names, ordinals = struct.unpack_from("<7I", image, directory + 12)
    index, = struct.unpack_from("<H", image, ordinals)
    if (count, named, index) != (1, 1, 0):
        raise ValueError("Unexpected RendOGL export count or ordinal index")
    name_ptr, = struct.unpack_from("<I", image, names)
    name = image[name_ptr:image.index(0, name_ptr)].decode("ascii")
    library = image[dll:image.index(0, dll)].decode("ascii")
    rva, = struct.unpack_from("<I", image, funcs)
    expected = ["LIBRARY", library, "EXPORTS", name, f"@{ordinal}"]
    if definition.split() != expected or base + rva != known.get("_" + name):
        raise ValueError("RendOGL export definition or address differs")
    return name


def verify_handler(obj, known, image, base, va, section, thunk, sites=None):
    """Relocate the two associated COMDATs, including back-references to catch blocks."""
    sections, symbols = obj
    thunk_va, info_va = HANDLERS[va]
    infos = {symbols[i][1] for _, i, _ in sections[thunk][1] if symbols[i][0].startswith("$T")}
    if len(infos) != 1:
        raise ValueError(f"{va:#x}: missing or ambiguous FuncInfo")
    info = infos.pop()
    locations = {section: va, thunk: thunk_va, info: info_va}
    for index in (thunk, info):
        data, records = sections[index]
        start = locations[index]
        linked = bytearray(data)
        for pos, ref, kind in records:
            symbol, sec, value = symbols[ref]
            if sec in locations:
                target = locations[sec] + value
            elif symbol in known:
                target = known[symbol]
            else:
                raise ValueError(f"{va:#x}: unresolved EH reference {symbol}")
            addend, = struct.unpack_from("<I", data, pos)
            if kind == 20:
                target -= start + pos + 4
            elif kind != 6:
                raise ValueError(f"{va:#x}: unsupported EH relocation {kind}")
            struct.pack_into("<I", linked, pos, (target + addend) & 0xFFFFFFFF)
        if not data or linked != image[start - base:start - base + len(data)]:
            raise ValueError(f"{va:#x}: EH mismatch at {start:#x}")
        if sites is not None:
            check_section_sites(sites, start, len(data), records, symbols)
    return locations


def verify(fn, obj, known, image, base, sites=None):
    sections, symbols = obj
    name = fn.get("symbol", fn["name"])
    va, end = int(fn["va"], 16), int(fn["end_va"], 16)
    expected = image[va - base:end - base]
    matches = [s for n, s, v in symbols.values() if s > 0 and not v and n in (name, "_" + name)]
    if len(matches) != 1 or not expected or len(expected) != end - va:
        raise ValueError(f"{name}: missing or ambiguous code range")
    section = matches[0]
    code, records = sections[section]
    if len(code) < len(expected) or code[len(expected):].strip(b"\x90"):
        raise ValueError(f"{name}: unexpected size, {len(code)} including alignment vs {len(expected)}")
    linked = bytearray(code[:len(expected)])
    # VC6 can pass the handler's FuncInfo directly to _setjmp3. Resolve
    # only the COMDAT identified and checked through the function's thunk.
    eh_locations = {}
    if va in HANDLERS:
        thunks = {symbols[i][1] for _, i, k in records
                  if k == 6 and symbols[i][0].startswith("$L") and symbols[i][1] != section}
        if len(thunks) != 1:
            raise ValueError(f"{name}: missing or ambiguous EH thunk")
        eh_locations = verify_handler(obj, known, image, base, va, section, thunks.pop(), sites)
    for pos, index, kind in records:
        sym, sec, value = symbols[index]
        if kind not in (6, 20) or pos < 0 or pos + 4 > len(linked):
            raise ValueError(f"{name}+{pos:#x}: unsupported relocation {kind}")
        addend, = struct.unpack_from("<I", code, pos)
        if sec == section:
            target = va + value
        elif sym == "??_C@_00A@?$AA@" and kind == 6:
            target = empty_string_va(obj, index)
        elif sym.startswith(("??_C@", "__real@")) and kind == 6:
            # Pooled literals can have multiple valid locations. Require the
            # full object literal at the referenced VA, including the NUL.
            literal = sections[sec][0][value:]
            if sym.startswith("??_C@"):
                literal = literal[:literal.index(0) + 1]
            else:
                literal = literal[:int(sym.split("@")[1])]
            target = struct.unpack_from("<I", expected, pos)[0] - addend
            offset = target - base
            if not literal or offset < 0 or image[offset:offset + len(literal)] != literal:
                raise ValueError(f"{name}+{pos:#x}: literal mismatch at {target:#x}: {literal!r}")
        elif sym.startswith(("$L", "$T")) and sec in eh_locations and kind == 6:
            target = eh_locations[sec] + value
        elif re.fullmatch(r"_DAT_20[0-9a-fA-F]{6}", sym):
            target = int(sym[5:], 16)
        elif sym in known:
            target = known[sym]
        else:
            raise ValueError(f"{name}+{pos:#x}: unresolved {sym}")
        if kind == 20:
            target -= va + pos + 4
        struct.pack_into("<I", linked, pos, (target + addend) & 0xFFFFFFFF)
    if linked != expected:
        pos = next(i for i, byte in enumerate(linked) if byte != expected[i])
        raise ValueError(f"{name}+{pos:#x}: got {linked[pos]:02x}, expected {expected[pos]:02x}")
    if sites is not None:
        check_section_sites(sites, va, len(linked), records, symbols)
    return len(linked), len(records)


def seh_sections(unit, obj):
    """VC6 __try scope tables point back into their parent code COMDAT."""
    sections, symbols = obj
    for fn in unit["functions"]:
        if "seh" not in fn:
            continue
        (body,) = [s for n, s, v in symbols.values() if n == fn["symbol"] and s > 0 and not v]
        (ref,) = [i for _, i, k in sections[body][1] if k == 6 and symbols[i][0].startswith("$T")]
        name, sec, start = symbols[ref]
        if sec <= 0 or start or len(sections[sec][0]) != 12:
            raise ValueError(f"{name}: invalid SEH scope table")
        yield name, sec, int(fn["seh"], 16), body, int(fn["va"], 16)


def verify_seh(unit, obj, image, base, sites):
    sections, symbols = obj
    total = 0
    for name, sec, address, body, va in seh_sections(unit, obj):
        data, records = sections[sec]
        linked = bytearray(data)
        if [pos for pos, _, _ in sorted(records)] not in ([8], [4, 8]):
            raise ValueError(f"{name}: invalid SEH handler offsets")
        for pos, ref, kind in records:
            _, target, offset = symbols[ref]
            if target != body or kind != 6 or offset >= len(sections[body][0]) or any(data[pos:pos+4]):
                raise ValueError(f"{name}: invalid SEH handler target")
            struct.pack_into("<I", linked, pos, va + offset)
        if address < base or linked != image[address-base:address-base+len(data)]:
            raise ValueError(f"{name}: SEH scope mismatch")
        check_section_sites(sites, address, len(data), records, symbols)
        total += len(data)
    return total


def unit_addresses(stem, unit, obj, known):
    _, symbols = obj
    local = known.copy()
    local.update(FOLDED.get(stem, {}))
    for name, _, address, _, _ in seh_sections(unit, obj):
        local[name] = address
    for fn in unit["functions"]:
        symbol = fn.get("symbol", "")
        if symbol.startswith("_$E"):
            local[symbol] = int(fn["va"], 16)
    if stem in GUARDS:
        bss = {sec for name, sec, _ in symbols.values() if name == ".bss"}
        guards = [name for name, sec, _ in symbols.values() if sec in bss and name.startswith("_$S")]
        if len(guards) != 1:
            raise ValueError(f"{stem}: expected a single array guard, found {guards}")
        local[guards[0]] = GUARDS[stem]
    return local


def type_sections(obj, stem, known):
    sections, symbols = obj
    for symbol, size in TYPE_DATA.get(stem, {}).items():
        (sec, value), = [(s, v) for n, s, v in symbols.values() if n == symbol and s > 0]
        prefix = 4 if symbol == "??_7type_info@@6B@" else 0
        if value != prefix or len(sections[sec][0]) != size:
            raise ValueError(f"{symbol}: invalid type descriptor layout")
        yield sec, known[symbol] - prefix


def verify_type_data(obj, stem, known, weak, image, base, sites):
    sections, symbols = obj
    total = 0
    for sec, address in type_sections(obj, stem, known):
        data, records = sections[sec]
        linked = bytearray(data)
        for pos, ref, kind in records:
            target = symbols[ref][0]
            if target == "??_Etype_info@@UAEPAXI@Z":
                fallback, search = weak.get(ref, (None, None))
                if search != 2 or symbols[fallback][0] != "??_Gtype_info@@UAEPAXI@Z":
                    raise ValueError("Invalid type_info deleting destructor alias")
                target = symbols[fallback][0]
            if kind != 6 or target not in known or data[pos:pos+4] != bytes(4):
                raise ValueError(f"{address:#x}: invalid type relocation")
            struct.pack_into("<I", linked, pos, known[target])
        offset = address - base
        if offset < 0 or linked != image[offset:offset+len(data)]:
            raise ValueError(f"{address:#x}: type data mismatch")
        check_section_sites(sites, address, len(data), records, symbols)
        total += len(data)
    return total


def static_data(obj, items, known, image, base, sites=None):
    """Compare initialized storage without pointer fixups, including kernel data."""
    sections, symbols = obj
    for name, size in items.items():
        (sec, start), = [(s, x) for n, s, x in symbols.values() if n == name and s > 0]
        data, records = sections[sec]
        offset = known[name] - base
        if sites is not None:
            check_sites(sites, known[name], size, ())
        # Unlike .data, the procedural data segment follows a large BSS range.
        _, rva, raw, pos, _ = rendogl_pe.SECTIONS["data"]
        if rva <= offset < rva + raw:
            if offset + size > rva + raw:
                raise ValueError(f"{name}: extends past kernel data")
            offset += pos - rva
        if any(start - 4 < pos < start + size for pos, _, _ in records):
            raise ValueError(f"{name}: unexpected data relocation")
        if (offset < 0 or start + size > len(data)
                or data[start:start + size] != image[offset:offset + size]):
            raise ValueError(f"{name}: static data mismatch")
    return sum(items.values())


def initializers(obj, known):
    sections, symbols = obj
    result = []
    for name, sec, _ in symbols.values():
        if name != ".CRT$XCU":
            continue
        data, records = sections[sec]
        if not data or data != bytes(4 * len(records)):
            raise ValueError("Invalid .CRT$XCU size or addends")
        for i, (pos, ref, kind) in enumerate(sorted(records)):
            symbol, target, value = symbols[ref]
            if pos != 4 * i or kind != 6 or target <= 0 or value or symbol not in known:
                raise ValueError(f"Invalid .CRT$XCU relocation for {symbol}")
            result.append(known[symbol])
    return result


def verify_startup(order, slots, image):
    if len(set(order)) != len(order) or set(order) != set(slots):
        raise ValueError("Missing or unexpected CRT initializer unit")
    pointers = [ptr for stem in order for ptr in slots[stem]]
    expected = struct.unpack_from("<28I", image, 0x9C000)
    if (0, *pointers, 0) != expected:
        raise ValueError("Incorrect RendOGL CRT initializer order or count")
    return len(pointers)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--unit", action="append", help="Unit stem; repeat for multiple units")
    selection.add_argument("--all", action="store_true", help="Include all unfinished functions")
    args = parser.parse_args()
    config = json.loads(CONFIG_PATH.read_text())
    image = (DECOMP_ROOT / config["binary"]).read_bytes()
    if hashlib.sha256(image).hexdigest() != config["sha256"]:
        raise SystemExit("RendOGL.dll SHA-256 mismatch")
    known = addresses(config)
    units = {Path(u["source"]).stem: u for u in config["units"]}
    by_va = {int(f["va"], 16): f for unit in units.values() for f in unit["functions"]}
    base = int(config["image_base"], 16)
    sites = highlow_sites(image, base)
    if PENDING - by_va.keys():
        raise ValueError("Pending function list contains an untracked address")
    checked = code_bytes = fixes_total = skipped = 0
    failures = data_size = 0
    slots = {}
    for stem in args.unit or units:
        if stem not in units:
            parser.error(f"Unknown unit: {stem}")
        unit = units[stem]
        weak = {}
        obj = read_coff(obj_path_for(unit), weak)
        local = unit_addresses(stem, unit, obj, known)
        entries = initializers(obj, local)
        if entries:
            slots[stem] = entries
        data_size += static_data(obj, STATIC_DATA.get(stem, {}), local, image, base, sites)
        data_size += verify_type_data(obj, stem, local, weak, image, base, sites)
        data_size += verify_seh(unit, obj, image, base, sites)
        if stem in SCRIPT_DATA:
            if stem == "procedure_parse":
                secs, syms = obj
                for va, count in SCRIPT_DATA[stem]:
                    name = f"_DAT_{va:08x}"
                    (sec, start), = [(s, pos) for n, s, pos in syms.values() if n == name and s > 0]
                    raw, recs = secs[sec]
                    length = 8 * (count + 1)
                    expected_sites = [p - start for p, _, _ in recs if start <= p < start + length]
                    check_sites(sites, va, length, expected_sites)
                    off = va - base
                    for p, ref, kind in recs:
                        if start <= p < start + length:
                            sname, ssec, spos = syms[ref]
                            lraw, _ = secs[ssec]
                            txt = lraw[spos:lraw.index(0, spos) + 1]
                            addr = struct.unpack_from("<I", image, off + (p - start))[0] - base
                            if image[addr:addr + len(txt)] != txt:
                                raise ValueError(f"{name}: bad literal {sname}")
                    # Verify non-pointer dword token IDs match image
                    rel_offs = {p - start for p, _, _ in recs if start <= p < start + length}
                    for i in range(0, length, 4):
                        if i not in rel_offs and raw[start + i:start + i + 4] != image[off + i:off + i + 4]:
                            raise ValueError(f"{name}+{i}: token mismatch")
                    data_size += length
            else:
                data_size += verify_script_data(obj, SCRIPT_DATA[stem], image, base, sites)
        if stem == "image":
            data_size += image_vtables(obj, weak, local, image, base)
        if stem == "renderer_core":
            data_size += renderer_vtables(obj, weak, local, image, base)
        if stem == "procedure_lifetime":
            for cls, (va, count) in PROCEDURE_TABLES.items():
                table = f"??_7{cls}@@6B@"
                data_size += verify_vtable(obj, table, count, local, image, base, weak)
                check_sites(sites, va, count * 4, range(0, count * 4, 4))
        if stem == "effector_allocate":
            data_size += verify_vtable(obj, "??_7OGLEffector@@6B@", 1, local, image, base)
        for cls, count in ELEMENT_TABLES.get(stem, ()):
            table = f"??_7{cls}@@6B@"
            data_size += verify_vtable(obj, table, count, local, image, base, weak)
            check_sites(sites, local[table], count * 4, range(0, count * 4, 4))
        if stem in ("program_lifetime", "program_component"):
            for cls in PROGRAM_TABLES:
                if cls.endswith("Component") == (stem == "program_component"):
                    slots_count = 1 if cls.endswith("Component") else 4
                    data_size += verify_vtable(obj, f"??_7{cls}@@6B@", slots_count, local, image, base, weak)
        if stem == "renderer_cvars":
            data_size += verify_cvars(obj, local, image, base)
        if stem == "font_load":
            # Four literal pointers followed by a null sentinel.
            va = local["_s_fontNames"]
            table = {"name": "_s_fontNames", "va": hex(va), "end_va": hex(va + 20)}
            data_size += verify(table, obj, local, image, base, sites)[0]
        if stem == "texture_state":
            data_size += verify_texture_filters(obj, local, image, base)
        if stem == "factory":
            definition = (DECOMP_ROOT / "src/RendOGL/RendOGL.def").read_text()
            name = verify_export(image, base, local, definition)
            print(f"RendOGL export: {name} at {local['_' + name]:#x}")
            data_size += verify_vtable(obj, "??_7CLightOGL@@6B@", 4, local, image, base)
        for symbol, address in FOLDED.get(stem, {}).items():
            verify(dict(by_va[address], symbol=symbol), obj, local, image, base, sites)
        count = size = relocs = 0
        for fn in unit["functions"]:
            if not (args.all or args.unit) and int(fn["va"], 16) in PENDING:
                skipped += 1
                continue
            try:
                length, fixes = verify(fn, obj, local, image, base, sites)
            except ValueError as error:
                print(f"FAIL {error}")
                failures += 1
                continue
            count += 1
            size += length
            relocs += fixes
        print(f"{stem}: {count}/{len(unit['functions'])} verified, {size} bytes, {relocs} relocations")
        checked += count
        code_bytes += size
        fixes_total += relocs
    if not args.unit:
        total = verify_startup(config["crt_order"], slots, image)
        check_sites(sites, 0x2009C000, 4 * (total + 2), range(4, 4 * (total + 1), 4))
        print(f"RendOGL: {total} CRT initializers in order; {data_size} initialized data bytes")
    print(f"RendOGL: {checked} functions verified, {code_bytes} bytes, {fixes_total} COFF relocations; "
          f"{failures} failed, {skipped} pending skipped")
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
