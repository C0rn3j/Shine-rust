// Included once per MBones layout by smd_bone_load.cpp.
    for (int i = 0; i < DAT_2017ec38->bones; ++i) {
#if SMD_BONE_LAYOUT == 0x11c
        SmdDiskBone11c* src = &DAT_2017ec24[i];
#elif SMD_BONE_LAYOUT == 0x124
        SmdDiskBone124* src = &DAT_2017ec20[i];
#elif SMD_BONE_LAYOUT == 0x144
        SmdDiskBone144* src = &DAT_2017ec1c[i];
#endif
        OGLSmdBone* bone = new OGLSmdBone(src->name);
        bone->bounds_min[0] = src->mins[0];
        bone->bounds_min[1] = src->mins[1];
        bone->bounds_min[2] = src->mins[2];
        bone->bounds_max[0] = src->maxs[0];
        bone->bounds_max[1] = src->maxs[1];
        bone->bounds_max[2] = src->maxs[2];
        memcpy(bone->bind_matrix, src->matrix, sizeof(src->matrix));
        float temp[3];
        ExtractMatrixTransformComponents(bone->bind_matrix, bone->base_translation, 0, 0, temp);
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
        SumBounds(temp, bone->bounds_min, bone->bounds_max);
        bone->center[0] = temp[0] * 0.5f;
        bone->center[1] = temp[1] * 0.5f;
        bone->center[2] = temp[2] * 0.5f;
        temp[0] = fabs(lo[0]) > fabs(hi[0]) ? lo[0] : hi[0];
        temp[1] = fabs(lo[1]) > fabs(hi[1]) ? lo[1] : hi[1];
        temp[2] = fabs(lo[2]) > fabs(hi[2]) ? lo[2] : hi[2];
        bone->radius = (float)sqrt(temp[2]*temp[2] + temp[1]*temp[1] + temp[0]*temp[0]);
        if (bone->radius > 8192.0f) {
            lo[0] = lo[1] = lo[2] = 0;
            hi[0] = hi[1] = hi[2] = 0;
            bone->radius = 0;
        }
        bone->flags = src->flags & ~2;
        bone->field_1d8 = -1;
#if SMD_BONE_LAYOUT == 0x11c
        bone->first_vertex = DAT_2017ec24[i].first_vertex;
        bone->vertex_count = DAT_2017ec24[i].vertex_count;
#else
        bone->first_vertex = src->first_vertex;
        bone->vertex_count = src->vertex_count;
#endif
        bone->transform_flags = src->transform_flags;
        {
            OGLSmdFace face;
            int count = src->face_count, first = src->first_face;
            for (int j = 0; j < count; ++j) {
                SmdDiskFace* in = &DAT_2017ec18[first + j];
                memset(&face, 0, sizeof(face));
                for (int k = 0; k < 3; ++k) {
                    face.vertices[k] = in->vertices[k];
                    face.texcoords[k] = in->texcoords[k];
                }
                AppendBoneFace(bone->faces, face);
            }
        }
        int count = src->parent_count, first = src->first_parent;
        for (int j = 0; j < count; ++j) {
            short* index = &DAT_2017ec0c[first + j];
            OGLSmdBoneLink* link = new OGLSmdBoneLink;
            link->source_index = index;
            AddItem(bone->parents, link);
        }
        count = src->child_count;
        first = src->first_child;
        for (j = 0; j < count; ++j) {
            short* index = &DAT_2017ec10[first + j];
            OGLSmdBoneLink* link = new OGLSmdBoneLink;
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
            memcpy(bone->render_items.data, DAT_2017ec00 + src->first_command,
                   src->command_count * sizeof(short));
#if SMD_BONE_LAYOUT == 0x124
        AddItem(bones, bone);
#else
        AddBone(bones, bone);
#endif
    }
