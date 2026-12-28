/* The few libde265 calls the measure needs, on one thread. The caller pushes one access unit, then
 * asks for pictures until there is none. */
#include <libde265/de265.h>
#include <stddef.h>
#include <stdint.h>

void *fw_de265_open(void) { return de265_new_decoder(); }

/* 0 on success, else libde265's error or warning. */
int fw_de265_push(void *decoder, const uint8_t *data, int length) {
	de265_error error = de265_push_data(decoder, data, length, 0, NULL);
	if (error != DE265_OK) return (int)error;
	de265_push_end_of_frame(decoder);
	return 0;
}

int fw_de265_flush(void *decoder) { return (int)de265_flush_data(decoder); }

/* The next picture: 1 with its planes, 0 when more data is needed, -1 on a refused unit (call
 * again). Planes stay valid until the next call. */
int fw_de265_next(void *decoder, const uint8_t **planes, int *strides, int *width, int *height) {
	int more = 1;
	while (more) {
		const struct de265_image *image = de265_get_next_picture(decoder);
		if (image != NULL) {
			if (de265_get_chroma_format(image) != de265_chroma_420) return -1;
			if (de265_get_bits_per_pixel(image, 0) != 8) return -1;
			for (int plane = 0; plane < 3; plane++)
				planes[plane] = de265_get_image_plane(image, plane, &strides[plane]);
			*width = de265_get_image_width(image, 0);
			*height = de265_get_image_height(image, 0);
			return 1;
		}
		more = 0;
		de265_error error = de265_decode(decoder, &more);
		if (error == DE265_ERROR_WAITING_FOR_INPUT_DATA) break;
		if (!de265_isOK(error)) return more ? -1 : 0;
	}
	return 0;
}

void fw_de265_close(void *decoder) { de265_free_decoder(decoder); }
