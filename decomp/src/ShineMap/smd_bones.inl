// Included once per MBones layout by smd_bones.cpp.
    for (int i = 0; i < g_pSmdInfo->bones; ++i) {
#if SMD_BONE_LAYOUT == 0x11c
        SmdDiskBone11c* src = &g_pSmdBones11c[i];
#elif SMD_BONE_LAYOUT == 0x124
        SmdDiskBone124* src = &g_pSmdBones124[i];
#elif SMD_BONE_LAYOUT == 0x144
        SmdDiskBone144* src = &g_pSmdBones144[i];
#endif
        CSmdBone* bone = new CSmdBone(src->name);
        bone->bounds_min[0] = src->mins[0];
        bone->bounds_min[1] = src->mins[1];
        bone->bounds_min[2] = src->mins[2];
        bone->bounds_max[0] = src->maxs[0];
        bone->bounds_max[1] = src->maxs[1];
        bone->bounds_max[2] = src->maxs[2];
        bone->raw_bounds_min[0] = src->raw_mins[0];
        bone->raw_bounds_min[1] = src->raw_mins[1];
        bone->raw_bounds_min[2] = src->raw_mins[2];
        bone->raw_bounds_max[0] = src->raw_maxs[0];
        bone->raw_bounds_max[1] = src->raw_maxs[1];
        bone->raw_bounds_max[2] = src->raw_maxs[2];
        bone->bounds2_min[0] = src->bounds2_min[0];
        bone->bounds2_min[1] = src->bounds2_min[1];
        bone->bounds2_min[2] = src->bounds2_min[2];
        bone->bounds2_max[0] = src->bounds2_max[0];
        bone->bounds2_max[1] = src->bounds2_max[1];
        bone->bounds2_max[2] = src->bounds2_max[2];
        memcpy(bone->bind_matrix, src->matrix, sizeof(src->matrix));
        float temp[3];
        DecomposeMatrixTransform(bone->bind_matrix, bone->base_translation, 0, 0, temp);
        bone->base_translation[0] += src->offset[0];
        bone->base_translation[1] += src->offset[1];
        bone->base_translation[2] += src->offset[2];
        bone->base_rotation[0] = (float)(temp[0] * 180.0f / 3.141592653589793);
        bone->base_rotation[1] = (float)(temp[1] * 180.0f / 3.141592653589793);
        float rotation_z = (float)(temp[2] * 180.0f / 3.141592653589793);
        bone->position[0] = bone->position[1] = bone->position[2] = 0;
        bone->rotation[0] = bone->rotation[1] = bone->rotation[2] = 0;
        bone->base_rotation[2] = rotation_z;
        float* lo = bone->bounds_min;
        float* hi = bone->bounds_max;
        bone->center[0] = (hi[0] + lo[0]) * 0.5f;
        bone->center[1] = (hi[1] + lo[1]) * 0.5f;
        bone->center[2] = (hi[2] + lo[2]) * 0.5f;
        temp[0] = fabs(lo[0]) > fabs(hi[0]) ? lo[0] : hi[0];
        temp[1] = fabs(lo[1]) > fabs(hi[1]) ? lo[1] : hi[1];
        temp[2] = fabs(lo[2]) > fabs(hi[2]) ? lo[2] : hi[2];
        bone->radius = (float)sqrt(temp[0]*temp[0] + temp[1]*temp[1] + temp[2]*temp[2]);
        if (bone->radius > 8192.0f) {
            lo[0] = lo[1] = lo[2] = 0;
            hi[0] = hi[1] = hi[2] = 0;
            bone->radius = 0;
        }
        bone->field_204 = (float)src->field_b8;
        bone->flags = src->flags & ~2;
        bone->field_20c = -1;
#if SMD_BONE_LAYOUT == 0x11c
        bone->first_vertex = g_pSmdBones11c[i].first_vertex;
        bone->vertex_count = g_pSmdBones11c[i].vertex_count;
#else
        bone->first_vertex = src->first_vertex;
        bone->vertex_count = src->vertex_count;
#endif
        bone->transform_flags = src->transform_flags;
        LoadSmdBoneFaces(bone, src->first_face, src->face_count);
        int count = src->parent_count;
        int first = src->first_parent;
        for (int j = 0; j < count; ++j) {
            short* index = &g_pSmdParents[first + j];
            CSmdBoneLink* link = new CSmdBoneLink;
            link->source_index = index;
            AddItem(bone->parents, link);
        }
        count = src->child_count;
        first = src->first_child;
        for (j = 0; j < count; ++j) {
            short* index = &g_pSmdChildren[first + j];
            CSmdBoneLink* link = new CSmdBoneLink;
            link->source_index = index;
            AddItem(bone->children, link);
        }
#if SMD_BONE_LAYOUT == 0x11c
        bone->render_items.InitializeSized(src->command_count);
#else
        LoadBoneEffects(bone, src);
        InitCommands(bone->render_items, src->command_count);
        if (src->command_count)
#endif
            memcpy(bone->render_items.data, g_pSmdCommands + src->first_command,
                   src->command_count * sizeof(short));
        AddItem(model->bones, bone);
    }
