import type { Locale } from './index';

/**
 * Exhaustive English-to-Thai translation table for every backend validation error, filter/search
 * error, status flash message, and framework message surfaced to the UI.
 *
 * Verified on every `npm run check` by `scripts/check-server-messages.mjs`.
 */
export const SERVER_MESSAGES_TH: Record<string, string> = {
    // Auth & account validation (src/auth/validation.rs, src/auth/service.rs)
    'Invalid username or password.': 'ชื่อผู้ใช้หรือรหัสผ่านไม่ถูกต้อง',
    'This username is already taken.': 'ชื่อผู้ใช้นี้ถูกใช้งานแล้ว',
    'This email address is already registered.': 'อีเมลนี้ถูกลงทะเบียนแล้ว',
    'An account with these details already exists.': 'มีบัญชีที่ใช้ข้อมูลนี้อยู่แล้ว',
    'The current password is incorrect.': 'รหัสผ่านปัจจุบันไม่ถูกต้อง',
    'The password is incorrect.': 'รหัสผ่านไม่ถูกต้อง',
    'Enter a username.': 'กรุณากรอกชื่อผู้ใช้',
    'Username must be 3 to 30 characters.': 'ชื่อผู้ใช้ต้องมีความยาว 3 ถึง 30 ตัวอักษร',
    'Username may contain only letters (a-z), numbers (0-9), underscores (_), and dots (.).':
        'ชื่อผู้ใช้ใช้ได้เฉพาะตัวอักษร (a-z) ตัวเลข (0-9) ขีดล่าง (_) และจุด (.) เท่านั้น',
    'Enter an email address.': 'กรุณากรอกอีเมล',
    'Email must be at most 254 characters.': 'อีเมลต้องยาวไม่เกิน 254 ตัวอักษร',
    'Enter a valid email address.': 'กรุณากรอกอีเมลให้ถูกต้อง',
    'Enter a password.': 'กรุณากรอกรหัสผ่าน',
    'Password must be 8 to 128 characters.': 'รหัสผ่านต้องมีความยาว 8 ถึง 128 ตัวอักษร',
    'Password must include lowercase, uppercase, a number, and a special character.':
        'รหัสผ่านต้องมีตัวพิมพ์เล็ก ตัวพิมพ์ใหญ่ ตัวเลข และอักขระพิเศษอย่างน้อยอย่างละ 1 ตัว',
    'Passwords do not match.': 'รหัสผ่านทั้งสองช่องไม่ตรงกัน',

    // Categories (src/categories/service.rs)
    'Choose an icon from the list.': 'กรุณาเลือกไอคอนจากรายการ',
    'Choose a color from the list.': 'กรุณาเลือกสีจากรายการ',
    'Enter a name up to 50 characters.': 'กรุณากรอกชื่อไม่เกิน 50 ตัวอักษร',
    'Enter a category name.': 'กรุณากรอกชื่อหมวดหมู่',
    'This name belongs to a hidden category. Unhide it below.': 'ชื่อนี้เป็นของหมวดหมู่ที่ซ่อนอยู่ กรุณายกเลิกการซ่อนด้านล่าง',
    'A category already uses this name.': 'มีหมวดหมู่ที่ใช้ชื่อนี้อยู่แล้ว',

    // Transactions & shared fields (src/transactions/*)
    'This transaction was modified elsewhere. Reload the page and try again.':
        'รายการนี้ถูกแก้ไขจากที่อื่นแล้ว กรุณารีโหลดหน้าแล้วลองใหม่อีกครั้ง',
    'Enter a title.': 'กรุณากรอกชื่อรายการ',
    'Title cannot contain control characters.': 'ชื่อรายการห้ามมีอักขระควบคุม',
    'Enter a title up to 100 characters.': 'กรุณากรอกชื่อรายการไม่เกิน 100 ตัวอักษร',
    'Note cannot contain control characters.': 'บันทึกช่วยจำห้ามมีอักขระควบคุม',
    'Enter a note up to 1,000 characters.': 'กรุณากรอกบันทึกช่วยจำไม่เกิน 1,000 ตัวอักษร',
    'Choose a valid category.': 'กรุณาเลือกหมวดหมู่ที่ถูกต้อง',
    'Choose an active category.': 'กรุณาเลือกหมวดหมู่ที่เปิดใช้งานอยู่',
    'Enter an amount.': 'กรุณากรอกจำนวนเงิน',
    'Enter a valid amount.': 'กรุณากรอกจำนวนเงินให้ถูกต้อง',
    'Enter an amount with up to 2 decimal places.': 'กรุณากรอกจำนวนเงินทศนิยมไม่เกิน 2 ตำแหน่ง',
    'Enter an amount between 0.01 and 9,999,999.99.': 'กรุณากรอกจำนวนเงินระหว่าง 0.01 ถึง 9,999,999.99',
    'Enter a valid due date.': 'กรุณาระบุวันครบกำหนดให้ถูกต้อง',
    'Due date must be today or in the future.': 'วันครบกำหนดต้องเป็นวันนี้หรือในอนาคต',
    'Enter a valid date and time.': 'กรุณาระบุวันที่และเวลาให้ถูกต้อง',
    'Payment method cannot contain control characters.': 'วิธีการชำระเงินห้ามมีอักขระควบคุม',
    'Enter a payment method up to 50 characters.': 'กรุณากรอกวิธีการชำระเงินไม่เกิน 50 ตัวอักษร',
    'You can add up to 10 tags.': 'เพิ่มแท็กได้สูงสุด 10 แท็ก',
    'Tags cannot be blank.': 'แท็กต้องไม่ว่างเปล่า',
    'Tags cannot contain control characters.': 'แท็กห้ามมีอักขระควบคุม',
    'Each tag must be up to 50 characters.': 'แต่ละแท็กต้องยาวไม่เกิน 50 ตัวอักษร',
    'Duplicate tags are not allowed.': 'ไม่สามารถเพิ่มแท็กซ้ำกันได้',

    // Search & filters (src/transactions/search.rs, src/reports/period.rs)
    'Enter at least 3 characters to search.': 'กรุณากรอกอย่างน้อย 3 ตัวอักษรเพื่อค้นหา',
    'Enter a search term up to 100 characters.': 'คำค้นหาต้องยาวไม่เกิน 100 ตัวอักษร',
    'Tag filter cannot contain control characters.': 'ตัวกรองแท็กห้ามมีอักขระควบคุม',
    'Tag filter must be up to 50 characters.': 'ตัวกรองแท็กต้องยาวไม่เกิน 50 ตัวอักษร',
    'Choose both start and end dates for a custom range.': 'กรุณาเลือกทั้งวันเริ่มต้นและวันสิ้นสุดสำหรับช่วงเวลาที่กำหนดเอง',
    'Enter valid YYYY-MM-DD dates for the custom range.': 'กรุณาระบุวันที่รูปแบบ YYYY-MM-DD ให้ถูกต้อง',
    'Start date must be on or before end date.': 'วันเริ่มต้นต้องอยู่ก่อนหรือตรงกับวันสิ้นสุด',

    // Attachments (src/attachments/service.rs, src/attachments/jpeg.rs)
    'Choose a valid JPEG image.': 'กรุณาเลือกไฟล์รูปภาพ JPEG ที่ถูกต้อง',
    'Choose a standard RGB or grayscale JPEG image.': 'กรุณาเลือกรูปภาพ JPEG แบบ RGB หรือขาวดำมาตรฐาน',
    'Attachment dimensions must not exceed 1600x1600 pixels.': 'ขนาดรูปภาพแนบต้องไม่เกิน 1600×1600 พิกเซล',
    'Attachment must not exceed 2 MB.': 'ขนาดไฟล์แนบต้องไม่เกิน 2 MB',

    // Recurring rules (src/recurring/service.rs)
    'This recurring rule was modified elsewhere. Reload the page and try again.':
        'กฎรายจ่ายประจำนี้ถูกแก้ไขจากที่อื่นแล้ว กรุณารีโหลดหน้าแล้วลองใหม่อีกครั้ง',
    'Choose a valid frequency unit.': 'กรุณาเลือกหน่วยความถี่ให้ถูกต้อง',
    'Enter a whole number between 1 and 1,000.': 'กรุณากรอกจำนวนเต็มระหว่าง 1 ถึง 1,000',
    'Enter a valid start date.': 'กรุณาระบุวันเริ่มต้นให้ถูกต้อง',
    'Enter a valid end date.': 'กรุณาระบุวันสิ้นสุดให้ถูกต้อง',
    'End date must be on or after the start date.': 'วันสิ้นสุดต้องตรงกับหรือหลังวันเริ่มต้น',

    // Settings (src/settings/service.rs)
    'Choose a timezone.': 'กรุณาเลือกเขตเวลา',
    'Choose a valid IANA timezone.': 'กรุณาเลือกเขตเวลา IANA ที่ถูกต้อง',

    // Status flash messages (src/http/handlers/*)
    'Password updated. Other devices have been logged out.': 'อัปเดตรหัสผ่านแล้ว และออกจากระบบอุปกรณ์อื่นทั้งหมดเรียบร้อย',
    'Logged out from all devices.': 'ออกจากระบบทุกอุปกรณ์เรียบร้อยแล้ว',
    'Your account has been permanently deleted.': 'ลบบัญชีของคุณอย่างถาวรเรียบร้อยแล้ว',
    'You have been logged out.': 'ออกจากระบบเรียบร้อยแล้ว',
    'Recurring rule created.': 'สร้างกฎรายจ่ายประจำแล้ว',
    'Recurring rule updated.': 'อัปเดตกฎรายจ่ายประจำแล้ว',
    'Recurring rule deleted.': 'ลบกฎรายจ่ายประจำแล้ว',
    'Timezone updated.': 'อัปเดตเขตเวลาแล้ว',
    'Payment confirmed.': 'ยืนยันการชำระเงินแล้ว',
    'This expense is already paid.': 'รายการนี้ชำระเงินแล้ว',
    'Payment confirmation reverted to pending.': 'เปลี่ยนสถานะกลับเป็นรอจ่ายแล้ว',
    'This expense can no longer be reverted to pending.': 'ไม่สามารถเปลี่ยนรายการนี้กลับเป็นรอจ่ายได้แล้ว',

    // Framework-generated messages (laravel-rust 0.3.0)
    'Too Many Attempts.': 'ทำรายการถี่เกินไป กรุณารอสักครู่แล้วลองใหม่อีกครั้ง',
    'Unauthenticated.': 'กรุณาเข้าสู่ระบบก่อนดำเนินการ',
    'Page Expired': 'หน้านี้หมดอายุแล้ว กรุณารีเฟรชแล้วลองใหม่อีกครั้ง',
    'Not Found': 'ไม่พบหน้าที่ต้องการ',
    Forbidden: 'ไม่มีสิทธิ์เข้าถึงหน้านี้',
    'Payload Too Large': 'ขนาดข้อมูลหรือไฟล์แนบใหญ่เกินกำหนด',
    'Server Error': 'เกิดข้อผิดพลาดในระบบ กรุณาลองใหม่อีกครั้ง',
    'The icon field is required.': 'กรุณาเลือกไอคอน',
    'The color field is required.': 'กรุณาเลือกสี',
};

const FRAMEWORK_PATTERNS_TH: Array<[RegExp, string]> = [
    [/^The .+ field is required\.$/, 'กรุณากรอกข้อมูลในช่องนี้'],
    [/^The .+ field must be true or false\.$/, 'ค่าที่ส่งไม่ถูกต้อง'],
    [/^The .+ field must be a string\.$/, 'ข้อมูลในช่องนี้ต้องเป็นข้อความ'],
    [/^The .+ field must be an array\.$/, 'รูปแบบข้อมูลรายการไม่ถูกต้อง'],
    [/^The .+ field must be a file\.$/, 'กรุณาเลือกไฟล์ที่ถูกต้อง'],
    [/^The .+ field is invalid\.$/, 'ข้อมูลในช่องนี้ไม่ถูกต้อง'],
];

/** Translates a server-provided validation/status message into the active locale, falling back to raw text. */
export function translateServerMessage(message: string, locale: Locale): string {
    if (locale === 'en' || message.length === 0) {
        return message;
    }
    const exact = SERVER_MESSAGES_TH[message];
    if (exact) {
        return exact;
    }
    for (const [pattern, translation] of FRAMEWORK_PATTERNS_TH) {
        if (pattern.test(message)) {
            return translation;
        }
    }
    return message;
}
